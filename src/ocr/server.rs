//! Reading text with a vision model on a server: any server with an
//! OpenAI-style `/chat/completions` that takes images, such as llama.cpp,
//! vLLM or Ollama. Every model is asked the same way, with its thinking
//! turned off, and every answer is cleaned the same way: thinking, special
//! tokens and layout boxes go, and a line repeated over and over is kept
//! once. Only DeepSeek's OCR models (`ReaderModel`, told by the model's
//! name) also get vLLM's repetition guard, which works only with their own
//! logits processor (D37).

use std::io::Cursor;
use std::sync::LazyLock;
use std::time::Duration;

use anyhow::{anyhow, Result};
use base64::Engine as _;
use regex::Regex;
use serde_json::{json, Value};

use crate::config::{ReaderModel, ReaderServer, ServerKind};
use crate::embed::local::explain;
use crate::net::ServerError;

/// Bigger images are scaled down first: vision models read at a few
/// thousand pixels at most, and a smaller request goes faster.
const MAX_SIDE: u32 = 2048;

/// The longest answer: a model that falls into repeating itself stops
/// here instead of running for minutes. With the image it fits in
/// DeepSeek-OCR-2's 8192 tokens, as some servers refuse a request whose
/// limit doesn't fit the model.
const MAX_TOKENS: u32 = 4096;

impl ReaderModel {
    pub const ALL: [ReaderModel; 2] = [ReaderModel::DeepSeekOcr2, ReaderModel::UnlimitedOcr2];

    /// The name the model's own guide serves it under, which its name on a
    /// server contains.
    pub fn served_name(self) -> &'static str {
        match self {
            ReaderModel::DeepSeekOcr2 => "deepseek-ai/DeepSeek-OCR-2",
            ReaderModel::UnlimitedOcr2 => "Unlimited-OCR-2",
        }
    }

    /// What the model's guide adds to each request: vLLM's repetition guard,
    /// which needs the model's own logits processor (vLLM must be started
    /// with it), and the special tokens kept, as the table cell tags <td>
    /// and </td> are special tokens for these models. A server that doesn't
    /// know a setting ignores it.
    fn request_settings(self) -> Value {
        match self {
            ReaderModel::DeepSeekOcr2 => json!({
                "skip_special_tokens": false,
                "vllm_xargs": {
                    "ngram_size": 30,
                    "window_size": 90,
                    "whitelist_token_ids": [128821, 128822]
                }
            }),
            ReaderModel::UnlimitedOcr2 => json!({
                "skip_special_tokens": false,
                "vllm_xargs": { "ngram_size": 35, "window_size": 128 }
            }),
        }
    }
}

/// Whether servers of type `kind` are asked to leave the model's thinking
/// out (`chat_template_kwargs`), which llama.cpp, vLLM and SGLang take and
/// a chat template without thinking ignores. OpenRouter passes requests on
/// to providers whose servers may refuse a field they don't know, so it
/// isn't asked.
fn asks_without_thinking(kind: ServerKind) -> bool {
    kind != ServerKind::OpenRouter
}

/// The image the tests send to a model: "Clipboard Manager" and a line with
/// a number, in black on white.
pub const TEST_IMAGE: &[u8] = include_bytes!("../../assets/read-test.png");

/// Reads the test image, to check that the model answers and to show how
/// well it reads: what it read, and how long that took.
pub fn test_read(cfg: ReaderServer) -> Result<(String, Duration)> {
    let img = image::load_from_memory(TEST_IMAGE)?;
    let start = std::time::Instant::now();
    let text = ServerReader::new(cfg).recognize(&img)?;
    Ok((text, start.elapsed()))
}

pub struct ServerReader {
    cfg: ReaderServer,
    agent: ureq::Agent,
}

impl ServerReader {
    pub fn new(cfg: ReaderServer) -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(180)))
            .http_status_as_error(false)
            .build()
            .into();
        Self { cfg, agent }
    }

    pub fn recognize(&self, img: &image::DynamicImage) -> Result<String> {
        let img = if img.width().max(img.height()) > MAX_SIDE {
            img.thumbnail(MAX_SIDE, MAX_SIDE)
        } else {
            img.clone()
        };
        let mut png = Vec::new();
        img.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)?;
        let image_url = format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&png)
        );
        let mut body = json!({
            "messages": [{ "role": "user", "content": [
                { "type": "image_url", "image_url": { "url": image_url } },
                { "type": "text", "text": self.cfg.prompt.trim() }
            ]}],
            "temperature": 0,
            "max_tokens": MAX_TOKENS,
            "stream": false
        });
        // Thinking would only slow the answer down.
        if asks_without_thinking(self.cfg.server_kind) {
            body["chat_template_kwargs"] = json!({ "enable_thinking": false });
        }
        // Told by the model's name each time.
        let known = crate::catalog::reader_kind(&self.cfg.model);
        if let Some(Value::Object(settings)) = known.map(ReaderModel::request_settings) {
            for (key, value) in settings {
                body[&key] = value;
            }
        }
        // An empty model name means "the server's default", so it is left out.
        if !self.cfg.model.trim().is_empty() {
            body["model"] = json!(self.cfg.model.trim());
        }
        // Only OpenRouter's providers that don't collect user data may
        // answer, unless the user let the others answer too.
        if self.cfg.server_kind == ServerKind::OpenRouter && !self.cfg.allows_data_collection {
            body["provider"] = json!({ "data_collection": "deny" });
        }
        let url = format!(
            "{}/chat/completions",
            self.cfg.base_url.trim().trim_end_matches('/')
        );
        let mut request = self.agent.post(&url);
        if !self.cfg.api_key.trim().is_empty() {
            request = request.header(
                "Authorization",
                format!("Bearer {}", self.cfg.api_key.trim()),
            );
        }
        let kind = self.cfg.server_kind;
        let mut response = request
            .send_json(&body)
            .map_err(|e| explain(kind, ServerError::unreachable(&url, &e), None))?;
        let status = response.status();
        let program = crate::net::program(response.headers());
        let program = program.as_deref();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| ServerError::unreachable(&url, &e))?;
        if !status.is_success() {
            let error = ServerError::from_answer(&url, status, &text);
            return Err(explain(kind, error, program).into());
        }
        let answer = serde_json::from_str(&text)
            .map_err(anyhow::Error::from)
            .and_then(|reply| reply_text(&reply))
            .map_err(|e| explain(kind, ServerError::bad_answer(&url, e), program))?;
        Ok(plain_text(&answer))
    }
}

/// How many times in a row the same line may come before the rest of the
/// run is taken for a model repeating itself.
const MOST_REPEATS: usize = 3;

/// A model's answer as the text it read, the same for every model: its
/// thinking, layout boxes with the kind of block each marks, special tokens
/// such as <|ref|> and page markers go; HTML and Markdown in the text stay;
/// a line that comes more than `MOST_REPEATS` times in a row, as from a
/// model stuck repeating itself, is kept once; and runs of empty lines
/// shrink to one.
fn plain_text(answer: &str) -> String {
    static THINKING: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?s)<think>.*?</think>").unwrap());
    // DeepSeek's layout boxes, each with the kind of block it marks:
    // <|ref|>title<|/ref|><|det|>[[x1, y1, x2, y2]]<|/det|>.
    static BOXES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(<\|ref\|>[^<>]*<\|/ref\|>)?<\|det\|>[^<>]*<\|/det\|>").unwrap()
    });
    // <|ref|>, <|grounding|> and the like, also with full-width bars, as
    // DeepSeek writes its own.
    static TOKENS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"<[|\x{FF5C}]/?[^|\x{FF5C}<>]{1,40}[|\x{FF5C}]>").unwrap());
    // Unlimited-OCR's page markers: pages don't run together.
    static PAGES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"</?PAGE>").unwrap());
    let text = THINKING.replace_all(answer, "");
    let text = BOXES.replace_all(&text, "");
    let text = TOKENS.replace_all(&text, "");
    let text = PAGES.replace_all(&text, "\n");
    let mut lines: Vec<&str> = Vec::new();
    let mut run = 0;
    for line in text.lines() {
        let line = line.trim_end();
        let same = lines.last() == Some(&line);
        run = if same { run + 1 } else { 1 };
        // At most one empty line in a row.
        if same && line.trim().is_empty() {
            continue;
        }
        lines.push(line);
        if run == MOST_REPEATS + 1 {
            // Stuck: the run keeps one copy, and its next lines are dropped.
            let keep = lines.len() - MOST_REPEATS;
            lines.truncate(keep);
        } else if run > MOST_REPEATS + 1 {
            lines.pop();
        }
    }
    lines.join("\n").trim().to_string()
}

/// The model's answer in a chat reply.
fn reply_text(reply: &Value) -> Result<String> {
    reply["choices"][0]["message"]["content"]
        .as_str()
        .map(|text| text.trim().to_string())
        .ok_or_else(|| anyhow!("the server's reply has no text"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_is_read_from_the_reply() {
        let reply = json!({ "choices": [{ "message": { "role": "assistant",
            "content": "  Invoice 42\nTotal: 1,250 SAR\n" } }] });
        assert_eq!(reply_text(&reply).unwrap(), "Invoice 42\nTotal: 1,250 SAR");
        assert!(reply_text(&json!({ "error": "no model" })).is_err());
    }

    /// READER_URL=<server address> READER_KEY=<key> READER_MODEL=<model>
    /// OCR_IMAGE=<image with the word "clipboard"> cargo test -- --ignored server_reader
    #[test]
    #[ignore]
    fn server_reader_reads_text() {
        let env = |name| std::env::var(name).unwrap_or_default();
        let reader = ServerReader::new(ReaderServer {
            base_url: env("READER_URL"),
            api_key: env("READER_KEY"),
            model: env("READER_MODEL"),
            ..Default::default()
        });
        let text = reader
            .recognize(&image::open(env("OCR_IMAGE")).unwrap())
            .unwrap();
        println!("{text}");
        assert!(text.to_lowercase().contains("clipboard"));
    }

    /// A stand-in chat server: answers one request with `answer` and keeps
    /// the request's JSON body.
    fn serve_once(answer: &str) -> (String, std::sync::mpsc::Receiver<Value>) {
        use std::io::{Read as _, Write as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let reply = json!({ "choices": [{ "message": { "content": answer } }] }).to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut request = Vec::new();
            let mut buf = [0u8; 65536];
            let body_start = loop {
                let n = stream.read(&mut buf).unwrap_or(0);
                if n == 0 {
                    return;
                }
                request.extend_from_slice(&buf[..n]);
                if let Some(at) = request.windows(4).position(|w| w == b"\r\n\r\n") {
                    break at + 4;
                }
            };
            let head = String::from_utf8_lossy(&request[..body_start]).to_lowercase();
            let length: usize = head
                .lines()
                .find_map(|l| l.strip_prefix("content-length:"))
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(0);
            while request.len() < body_start + length {
                let n = stream.read(&mut buf).unwrap_or(0);
                if n == 0 {
                    break;
                }
                request.extend_from_slice(&buf[..n]);
            }
            let _ = tx.send(serde_json::from_slice(&request[body_start..]).unwrap_or(Value::Null));
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            );
        });
        (url, rx)
    }

    fn reader_for(model: &str, url: String) -> ServerReader {
        ServerReader::new(ReaderServer {
            base_url: url,
            model: model.to_string(),
            ..Default::default()
        })
    }

    #[test]
    fn every_model_is_asked_and_answered_the_same_way() {
        let models = ["minicpm-ocr", "ggml-org/GLM-OCR-GGUF", ""];
        for model in ReaderModel::ALL
            .map(ReaderModel::served_name)
            .into_iter()
            .chain(models)
        {
            let (url, request) =
                serve_once("<think>A title.</think><|ref|>title<|/ref|><|det|>[[10, 20, 300, 40]]<|/det|>\nInvoice 42");
            let text = reader_for(model, url)
                .recognize(&image::DynamicImage::new_rgb8(8, 8))
                .unwrap();
            assert_eq!(text, "Invoice 42", "{model}");
            let body = request.recv().unwrap();
            // The prompt every model gets, with its thinking off.
            assert_eq!(
                body["messages"][0]["content"][1]["text"],
                ReaderServer::PROMPT
            );
            assert_eq!(body["max_tokens"], MAX_TOKENS);
            assert_eq!(body["chat_template_kwargs"]["enable_thinking"], false);
            match crate::catalog::reader_kind(model) {
                Some(ReaderModel::DeepSeekOcr2) => {
                    assert_eq!(body["skip_special_tokens"], false);
                    assert_eq!(body["vllm_xargs"]["ngram_size"], 30);
                    assert_eq!(
                        body["vllm_xargs"]["whitelist_token_ids"],
                        json!([128821, 128822])
                    );
                }
                Some(ReaderModel::UnlimitedOcr2) => {
                    assert_eq!(body["skip_special_tokens"], false);
                    assert_eq!(body["vllm_xargs"]["ngram_size"], 35);
                }
                None => {
                    assert!(body.get("vllm_xargs").is_none());
                    assert!(body.get("skip_special_tokens").is_none());
                }
            }
        }
    }

    #[test]
    fn the_reading_test_sends_its_image_and_returns_the_answer() {
        let (url, request) = serve_once("Clipboard Manager\nReading test: invoice 4821");
        let (text, _) = test_read(ReaderServer {
            base_url: url,
            ..Default::default()
        })
        .unwrap();
        assert!(text.starts_with("Clipboard Manager"));
        let body = request.recv().unwrap();
        let image = body["messages"][0]["content"][0]["image_url"]["url"]
            .as_str()
            .unwrap();
        assert!(image.starts_with("data:image/png;base64,"));
    }

    #[test]
    fn openrouter_is_asked_to_keep_no_data() {
        let (url, request) = serve_once("Clipboard Manager");
        ServerReader::new(ReaderServer {
            server_kind: ServerKind::OpenRouter,
            base_url: url,
            ..Default::default()
        })
        .recognize(&image::DynamicImage::new_rgb8(8, 8))
        .unwrap();
        assert_eq!(
            request.recv().unwrap()["provider"]["data_collection"],
            "deny"
        );
        // Unless the user lets every provider answer.
        let (url, request) = serve_once("Clipboard Manager");
        test_read(ReaderServer {
            server_kind: ServerKind::OpenRouter,
            base_url: url,
            allows_data_collection: true,
            ..Default::default()
        })
        .unwrap();
        assert!(request.recv().unwrap().get("provider").is_none());
        // Other servers don't get it.
        let (url, request) = serve_once("Clipboard Manager");
        test_read(ReaderServer {
            base_url: url,
            ..Default::default()
        })
        .unwrap();
        assert!(request.recv().unwrap().get("provider").is_none());
    }

    #[test]
    fn a_model_gets_the_prompt_as_written_and_its_text_as_it_came() {
        let (url, request) = serve_once("<think>\nA table.\n</think>\n| a | b |");
        let reader = ServerReader::new(ReaderServer {
            base_url: url,
            model: "ggml-org/GLM-OCR-GGUF".into(),
            prompt: "Read it.".into(),
            ..Default::default()
        });
        let text = reader
            .recognize(&image::DynamicImage::new_rgb8(8, 8))
            .unwrap();
        assert_eq!(text, "| a | b |");
        let body = request.recv().unwrap();
        assert_eq!(body["messages"][0]["content"][1]["text"], "Read it.");
        assert_eq!(body["max_tokens"], MAX_TOKENS);
        assert_eq!(body["model"], "ggml-org/GLM-OCR-GGUF");
        for setting in ["vllm_xargs", "skip_special_tokens"] {
            assert!(body.get(setting).is_none(), "{setting}");
        }
    }

    #[test]
    fn openrouter_is_not_asked_to_leave_thinking_out() {
        let (url, request) = serve_once("Clipboard Manager");
        test_read(ReaderServer {
            server_kind: ServerKind::OpenRouter,
            base_url: url,
            ..Default::default()
        })
        .unwrap();
        assert!(request
            .recv()
            .unwrap()
            .get("chat_template_kwargs")
            .is_none());
    }

    #[test]
    fn markup_becomes_plain_text() {
        // DeepSeek's layout boxes with their kind of block, other tags, and
        // its own full-width tokens.
        assert_eq!(
            plain_text(
                "<|ref|>text<|/ref|><|det|>[[1, 2, 3, 4], [5, 6, 7, 8]]<|/det|>\n<|ref|>Total<|/ref|>: 12<\u{FF5C}end\u{2581}of\u{2581}sentence\u{FF5C}>"
            ),
            "Total: 12"
        );
        // Thinking, if the server left it on.
        assert_eq!(
            plain_text("<think>\nA receipt.\n</think>\n\nTotal: 12"),
            "Total: 12"
        );
        // Unlimited-OCR's page markers: pages don't run together.
        assert_eq!(
            plain_text("<PAGE>First page<PAGE>Second page"),
            "First page\nSecond page"
        );
        // HTML and Markdown in the text stay as they are.
        let table = "<table><tr><td>Tea &amp; milk</td><td>12</td></tr></table>";
        assert_eq!(plain_text(table), table);
        let table = "| Item | Price |\n|---|:---:|\n| Tea | 12 |";
        assert_eq!(plain_text(table), table);
        // Formulas and other text stay; empty lines shrink to one.
        assert_eq!(
            plain_text("E = mc^2\n\n\n\\frac{a}{b}"),
            "E = mc^2\n\n\\frac{a}{b}"
        );
    }

    #[test]
    fn a_line_repeated_over_and_over_is_kept_once() {
        let stuck = format!("Total: 12\n{}Thanks", "Item 4\n".repeat(40));
        assert_eq!(plain_text(&stuck), "Total: 12\nItem 4\nThanks");
        // Up to three in a row may be the text itself.
        let column = "0.00\n0.00\n0.00\nSum";
        assert_eq!(plain_text(column), column);
        assert_eq!(plain_text("a\na\na\na"), "a");
        // A run that comes back later is cut again.
        let twice = format!("{}x\n{}", "a\n".repeat(5), "a\n".repeat(5));
        assert_eq!(plain_text(&twice), "a\nx\na");
    }
}
