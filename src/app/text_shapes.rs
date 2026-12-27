//! Contextual transforms, grouped menu actions, quick pills and Combine-mode
//! pipelines for every kind of copied item (Text, Code/JSON, Link, Image,
//! Files, and copied file/folder text paths). Original history items stay
//! untouched; transforms run on copy/paste.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use base64::Engine;

use super::icons::Icon;
use super::*;

#[path = "text_shapes_extra.rs"]
mod extra;

/// Section header for grouped entries in the Copy/Paste split-button menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShapeGroup {
    FormatConvert,
    Cleanup,
    Arabic,
    LinesCase,
    Smart,
    Developer,
    LinkClean,
    LinkCopyAs,
    ImageCopy,
    ImageExport,
    FilePaths,
    FileActions,
}

impl ShapeGroup {
    pub(crate) fn label(self) -> String {
        match self {
            ShapeGroup::FormatConvert => t!("group-format-convert"),
            ShapeGroup::Cleanup => t!("group-cleanup"),
            ShapeGroup::Arabic => t!("group-arabic"),
            ShapeGroup::LinesCase => t!("group-lines-case"),
            ShapeGroup::Smart => t!("group-smart"),
            ShapeGroup::Developer => t!("group-developer"),
            ShapeGroup::LinkClean => t!("group-link-clean"),
            ShapeGroup::LinkCopyAs => t!("group-link-copy-as"),
            ShapeGroup::ImageCopy => t!("group-image-copy"),
            ShapeGroup::ImageExport => t!("group-image-export"),
            ShapeGroup::FilePaths => t!("group-file-paths"),
            ShapeGroup::FileActions => t!("group-file-actions"),
        }
    }
}

/// A pure text transform applied on copy/paste (combinable in Combine mode).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ClipTransform {
    // Cleanup
    Trim,
    CollapseSpaces,
    RemoveEmptyLines,
    StripMarkdown,
    StripHtml,
    // Arabic
    NormalizeArabic,
    RemoveTashkeel,
    ArabicToLatinDigits,
    LatinToArabicDigits,
    // Lines & Case
    DeduplicateLines,
    SortLines,
    ReverseLines,
    CountDuplicates,
    BulletList,
    NumberedList,
    JoinComma,
    QuoteLines,
    OneLine,
    TitleCase,
    UpperCase,
    LowerCase,
    CamelCase,
    SnakeCase,
    KebabCase,
    // Code & JSON
    TidyJson,
    MinifyJson,
    JsonToYaml,
    MarkdownCodeBlock,
    EscapeJsonString,
    UnescapeJsonString,
    // Smart detected & Dev
    DecodeJwt,
    DecodeBase64,
    EncodeBase64,
    HashSha256,
    InspectUuid,
    ExplainCron,
    CurlToJson,
    TableToMarkdown,
    TableToJson,
    MaskSecrets,
    UnixTimestampToDate,
    ExtractUrls,
    ExtractEmails,
    ColorToHsl,
    // Link transforms
    CleanUrl,
    UrlWithoutQuery,
    UrlDecode,
    UrlDomain,
    UrlPath,
    UrlToMarkdown,
    UrlToHtml,
    UrlToCurl,
    UrlDefang,
    UrlRefang,
    UrlQueryToJson,
    // File path text transforms
    FileFullPaths,
    FileQuotedPaths,
    FileForwardSlashes,
    FileWslPath,
    FileNamesOnly,
}

impl ClipTransform {
    /// Stable serialized identifier for user-saved Combine presets.
    pub(crate) fn stable_id(self) -> &'static str {
        match self {
            Self::Trim => "trim",
            Self::CollapseSpaces => "collapse_spaces",
            Self::RemoveEmptyLines => "remove_empty_lines",
            Self::StripMarkdown => "strip_markdown",
            Self::StripHtml => "strip_html",
            Self::NormalizeArabic => "normalize_arabic",
            Self::RemoveTashkeel => "remove_tashkeel",
            Self::ArabicToLatinDigits => "arabic_to_latin_digits",
            Self::LatinToArabicDigits => "latin_to_arabic_digits",
            Self::DeduplicateLines => "deduplicate_lines",
            Self::SortLines => "sort_lines",
            Self::ReverseLines => "reverse_lines",
            Self::CountDuplicates => "count_duplicates",
            Self::BulletList => "bullet_list",
            Self::NumberedList => "numbered_list",
            Self::JoinComma => "join_comma",
            Self::QuoteLines => "quote_lines",
            Self::OneLine => "one_line",
            Self::TitleCase => "title_case",
            Self::UpperCase => "upper_case",
            Self::LowerCase => "lower_case",
            Self::CamelCase => "camel_case",
            Self::SnakeCase => "snake_case",
            Self::KebabCase => "kebab_case",
            Self::TidyJson => "tidy_json",
            Self::MinifyJson => "minify_json",
            Self::JsonToYaml => "json_to_yaml",
            Self::MarkdownCodeBlock => "markdown_code_block",
            Self::EscapeJsonString => "escape_json_string",
            Self::UnescapeJsonString => "unescape_json_string",
            Self::DecodeJwt => "decode_jwt",
            Self::DecodeBase64 => "decode_base64",
            Self::EncodeBase64 => "encode_base64",
            Self::HashSha256 => "hash_sha256",
            Self::InspectUuid => "inspect_uuid",
            Self::ExplainCron => "explain_cron",
            Self::CurlToJson => "curl_to_json",
            Self::TableToMarkdown => "table_to_markdown",
            Self::TableToJson => "table_to_json",
            Self::MaskSecrets => "mask_secrets",
            Self::UnixTimestampToDate => "unix_timestamp_to_date",
            Self::ExtractUrls => "extract_urls",
            Self::ExtractEmails => "extract_emails",
            Self::ColorToHsl => "color_to_hsl",
            Self::CleanUrl => "clean_url",
            Self::UrlWithoutQuery => "url_without_query",
            Self::UrlDecode => "url_decode",
            Self::UrlDomain => "url_domain",
            Self::UrlPath => "url_path",
            Self::UrlToMarkdown => "url_to_markdown",
            Self::UrlToHtml => "url_to_html",
            Self::UrlToCurl => "url_to_curl",
            Self::UrlDefang => "url_defang",
            Self::UrlRefang => "url_refang",
            Self::UrlQueryToJson => "url_query_to_json",
            Self::FileFullPaths => "file_full_paths",
            Self::FileQuotedPaths => "file_quoted_paths",
            Self::FileForwardSlashes => "file_forward_slashes",
            Self::FileWslPath => "file_wsl_path",
            Self::FileNamesOnly => "file_names_only",
        }
    }

    pub(crate) fn from_stable_id(id: &str) -> Option<Self> {
        Some(match id {
            "trim" => Self::Trim,
            "collapse_spaces" => Self::CollapseSpaces,
            "remove_empty_lines" => Self::RemoveEmptyLines,
            "strip_markdown" => Self::StripMarkdown,
            "strip_html" => Self::StripHtml,
            "normalize_arabic" => Self::NormalizeArabic,
            "remove_tashkeel" => Self::RemoveTashkeel,
            "arabic_to_latin_digits" => Self::ArabicToLatinDigits,
            "latin_to_arabic_digits" => Self::LatinToArabicDigits,
            "deduplicate_lines" => Self::DeduplicateLines,
            "sort_lines" => Self::SortLines,
            "reverse_lines" => Self::ReverseLines,
            "count_duplicates" => Self::CountDuplicates,
            "bullet_list" => Self::BulletList,
            "numbered_list" => Self::NumberedList,
            "join_comma" => Self::JoinComma,
            "quote_lines" => Self::QuoteLines,
            "one_line" => Self::OneLine,
            "title_case" => Self::TitleCase,
            "upper_case" => Self::UpperCase,
            "lower_case" => Self::LowerCase,
            "camel_case" => Self::CamelCase,
            "snake_case" => Self::SnakeCase,
            "kebab_case" => Self::KebabCase,
            "tidy_json" => Self::TidyJson,
            "minify_json" => Self::MinifyJson,
            "json_to_yaml" => Self::JsonToYaml,
            "markdown_code_block" => Self::MarkdownCodeBlock,
            "escape_json_string" => Self::EscapeJsonString,
            "unescape_json_string" => Self::UnescapeJsonString,
            "decode_jwt" => Self::DecodeJwt,
            "decode_base64" => Self::DecodeBase64,
            "encode_base64" => Self::EncodeBase64,
            "hash_sha256" => Self::HashSha256,
            "inspect_uuid" => Self::InspectUuid,
            "explain_cron" => Self::ExplainCron,
            "curl_to_json" => Self::CurlToJson,
            "table_to_markdown" => Self::TableToMarkdown,
            "table_to_json" => Self::TableToJson,
            "mask_secrets" => Self::MaskSecrets,
            "unix_timestamp_to_date" => Self::UnixTimestampToDate,
            "extract_urls" => Self::ExtractUrls,
            "extract_emails" => Self::ExtractEmails,
            "color_to_hsl" => Self::ColorToHsl,
            "clean_url" => Self::CleanUrl,
            "url_without_query" => Self::UrlWithoutQuery,
            "url_decode" => Self::UrlDecode,
            "url_domain" => Self::UrlDomain,
            "url_path" => Self::UrlPath,
            "url_to_markdown" => Self::UrlToMarkdown,
            "url_to_html" => Self::UrlToHtml,
            "url_to_curl" => Self::UrlToCurl,
            "url_defang" => Self::UrlDefang,
            "url_refang" => Self::UrlRefang,
            "url_query_to_json" => Self::UrlQueryToJson,
            "file_full_paths" => Self::FileFullPaths,
            "file_quoted_paths" => Self::FileQuotedPaths,
            "file_forward_slashes" => Self::FileForwardSlashes,
            "file_wsl_path" => Self::FileWslPath,
            "file_names_only" => Self::FileNamesOnly,
            _ => return None,
        })
    }

    pub(super) fn icon(self) -> Icon {
        match self {
            ClipTransform::OneLine
            | ClipTransform::DeduplicateLines
            | ClipTransform::SortLines
            | ClipTransform::ReverseLines
            | ClipTransform::CountDuplicates
            | ClipTransform::BulletList
            | ClipTransform::NumberedList
            | ClipTransform::JoinComma
            | ClipTransform::QuoteLines => Icon::List,
            ClipTransform::TidyJson
            | ClipTransform::MinifyJson
            | ClipTransform::JsonToYaml
            | ClipTransform::MarkdownCodeBlock
            | ClipTransform::EscapeJsonString
            | ClipTransform::UnescapeJsonString
            | ClipTransform::DecodeJwt
            | ClipTransform::DecodeBase64
            | ClipTransform::EncodeBase64
            | ClipTransform::CurlToJson
            | ClipTransform::TableToJson
            | ClipTransform::UrlToCurl
            | ClipTransform::UrlQueryToJson => Icon::Code,
            ClipTransform::TableToMarkdown => Icon::Grid,
            ClipTransform::HashSha256 | ClipTransform::MaskSecrets | ClipTransform::UrlDefang => {
                Icon::Lock
            }
            ClipTransform::InspectUuid => Icon::Info,
            ClipTransform::CleanUrl | ClipTransform::UrlRefang => Icon::Sparkle,
            ClipTransform::UrlWithoutQuery
            | ClipTransform::UrlDecode
            | ClipTransform::UrlDomain
            | ClipTransform::UrlPath
            | ClipTransform::UrlToMarkdown
            | ClipTransform::UrlToHtml
            | ClipTransform::ExtractUrls => Icon::Link,
            ClipTransform::UnixTimestampToDate | ClipTransform::ExplainCron => Icon::Time,
            ClipTransform::ColorToHsl => Icon::Palette,
            ClipTransform::NormalizeArabic
            | ClipTransform::RemoveTashkeel
            | ClipTransform::ArabicToLatinDigits
            | ClipTransform::LatinToArabicDigits => Icon::Language,
            ClipTransform::FileFullPaths
            | ClipTransform::FileQuotedPaths
            | ClipTransform::FileForwardSlashes
            | ClipTransform::FileWslPath
            | ClipTransform::FileNamesOnly => Icon::File,
            _ => Icon::Text,
        }
    }

    /// Canonical execution order when multiple transforms are combined in
    /// Combine mode: Decode/Extract -> Cleanup -> Arabic -> Link clean ->
    /// Lines -> Case -> Format -> Code/JSON -> Output -> Encode.
    pub(crate) fn pipeline_order(self) -> u8 {
        match self {
            // Decode / Extract first so later case or cleanup steps never
            // corrupt Base64, JWT, URLs or escaped strings.
            ClipTransform::UrlRefang => 4,
            ClipTransform::DecodeJwt => 5,
            ClipTransform::DecodeBase64 => 6,
            ClipTransform::UnescapeJsonString => 7,
            ClipTransform::ExtractUrls => 8,
            ClipTransform::ExtractEmails => 9,
            ClipTransform::UnixTimestampToDate => 10,
            ClipTransform::InspectUuid => 10,
            ClipTransform::ExplainCron => 10,
            ClipTransform::CurlToJson => 11,
            ClipTransform::ColorToHsl => 11,
            // Cleanup & redaction
            ClipTransform::StripHtml => 15,
            ClipTransform::StripMarkdown => 16,
            ClipTransform::MaskSecrets => 16,
            ClipTransform::Trim => 17,
            ClipTransform::CollapseSpaces => 18,
            ClipTransform::RemoveEmptyLines => 19,
            // Arabic
            ClipTransform::RemoveTashkeel => 25,
            ClipTransform::NormalizeArabic => 26,
            ClipTransform::ArabicToLatinDigits => 27,
            ClipTransform::LatinToArabicDigits => 28,
            // Link cleaning
            ClipTransform::CleanUrl => 30,
            ClipTransform::UrlWithoutQuery => 31,
            ClipTransform::UrlDecode => 32,
            // Lines
            ClipTransform::DeduplicateLines => 40,
            ClipTransform::SortLines => 41,
            ClipTransform::ReverseLines => 42,
            ClipTransform::CountDuplicates => 43,
            // Case
            ClipTransform::TitleCase => 50,
            ClipTransform::UpperCase => 51,
            ClipTransform::LowerCase => 52,
            ClipTransform::CamelCase => 53,
            ClipTransform::SnakeCase => 54,
            ClipTransform::KebabCase => 55,
            // Line shaping & tables
            ClipTransform::BulletList => 60,
            ClipTransform::NumberedList => 60,
            ClipTransform::JoinComma => 60,
            ClipTransform::QuoteLines => 60,
            ClipTransform::OneLine => 61,
            ClipTransform::TableToMarkdown => 65,
            ClipTransform::TableToJson => 65,
            // Code / JSON output
            ClipTransform::TidyJson => 70,
            ClipTransform::MinifyJson => 71,
            ClipTransform::JsonToYaml => 72,
            ClipTransform::MarkdownCodeBlock => 73,
            ClipTransform::EscapeJsonString => 74,
            // Link output formatting
            ClipTransform::UrlDomain => 76,
            ClipTransform::UrlPath => 76,
            ClipTransform::UrlToMarkdown => 77,
            ClipTransform::UrlToHtml => 78,
            ClipTransform::UrlToCurl => 78,
            ClipTransform::UrlDefang => 78,
            ClipTransform::UrlQueryToJson => 79,
            // Encode / Hash last
            ClipTransform::EncodeBase64 => 85,
            ClipTransform::HashSha256 => 86,
            // File path text transforms
            ClipTransform::FileFullPaths => 90,
            ClipTransform::FileQuotedPaths => 91,
            ClipTransform::FileForwardSlashes => 92,
            ClipTransform::FileWslPath => 92,
            ClipTransform::FileNamesOnly => 93,
        }
    }

    /// Mutually exclusive group id for Combine mode: selecting a transform
    /// automatically deselects any previously chosen transform in the same group.
    pub(crate) fn conflict_group(self) -> Option<u8> {
        match self {
            ClipTransform::TitleCase
            | ClipTransform::UpperCase
            | ClipTransform::LowerCase
            | ClipTransform::CamelCase
            | ClipTransform::SnakeCase
            | ClipTransform::KebabCase => Some(1),
            ClipTransform::TidyJson | ClipTransform::MinifyJson | ClipTransform::JsonToYaml => {
                Some(2)
            }
            ClipTransform::ArabicToLatinDigits | ClipTransform::LatinToArabicDigits => Some(3),
            ClipTransform::OneLine
            | ClipTransform::BulletList
            | ClipTransform::NumberedList
            | ClipTransform::JoinComma
            | ClipTransform::QuoteLines => Some(4),
            ClipTransform::UrlDomain
            | ClipTransform::UrlPath
            | ClipTransform::UrlToMarkdown
            | ClipTransform::UrlToHtml
            | ClipTransform::UrlToCurl
            | ClipTransform::UrlDefang
            | ClipTransform::UrlQueryToJson => Some(5),
            ClipTransform::DecodeBase64 | ClipTransform::EncodeBase64 => Some(6),
            ClipTransform::EscapeJsonString | ClipTransform::UnescapeJsonString => Some(7),
            ClipTransform::ExtractUrls | ClipTransform::ExtractEmails => Some(8),
            ClipTransform::TableToMarkdown | ClipTransform::TableToJson => Some(9),
            ClipTransform::DeduplicateLines | ClipTransform::CountDuplicates => Some(10),
            _ => None,
        }
    }

    /// Whether this transform makes sense to chain with others in Combine mode.
    pub(crate) fn combinable(self) -> bool {
        !matches!(
            self,
            ClipTransform::FileFullPaths
                | ClipTransform::FileQuotedPaths
                | ClipTransform::FileForwardSlashes
                | ClipTransform::FileWslPath
                | ClipTransform::FileNamesOnly
        )
    }

    /// The text in its new shape; empty when the transform produces nothing.
    pub(super) fn apply(self, text: &str, marks: &crate::markdown::Marks) -> String {
        match self {
            ClipTransform::Trim => text.trim().to_string(),
            ClipTransform::CollapseSpaces => collapse_spaces(text),
            ClipTransform::RemoveEmptyLines => remove_empty_lines(text),
            ClipTransform::StripMarkdown => crate::markdown::plain(text, marks),
            ClipTransform::StripHtml => strip_html(text),
            ClipTransform::NormalizeArabic => normalize_arabic(text),
            ClipTransform::RemoveTashkeel => remove_tashkeel(text),
            ClipTransform::ArabicToLatinDigits => arabic_to_latin_digits(text),
            ClipTransform::LatinToArabicDigits => latin_to_arabic_digits(text),
            ClipTransform::DeduplicateLines => deduplicate_lines(text),
            ClipTransform::SortLines => sort_lines(text),
            ClipTransform::ReverseLines => extra::reverse_lines(text),
            ClipTransform::CountDuplicates => extra::count_duplicates(text),
            ClipTransform::BulletList => bullet_list(text),
            ClipTransform::NumberedList => extra::numbered_list(text),
            ClipTransform::JoinComma => extra::join_comma(text),
            ClipTransform::QuoteLines => extra::quote_lines(text),
            ClipTransform::OneLine => one_line(text),
            ClipTransform::TitleCase => title_case(text),
            ClipTransform::UpperCase => text.to_uppercase(),
            ClipTransform::LowerCase => text.to_lowercase(),
            ClipTransform::CamelCase => to_camel_case(text),
            ClipTransform::SnakeCase => to_separated_case(text, '_'),
            ClipTransform::KebabCase => to_separated_case(text, '-'),
            ClipTransform::TidyJson => crate::json::tidy(text).unwrap_or_default(),
            ClipTransform::MinifyJson => crate::json::minify(text).unwrap_or_default(),
            ClipTransform::JsonToYaml => crate::json::to_yaml(text).unwrap_or_default(),
            ClipTransform::MarkdownCodeBlock => markdown_code_block(text),
            ClipTransform::EscapeJsonString => crate::json::escape_string(text),
            ClipTransform::UnescapeJsonString => {
                crate::json::unescape_string(text).unwrap_or_default()
            }
            ClipTransform::DecodeJwt => decode_jwt(text).unwrap_or_default(),
            ClipTransform::DecodeBase64 => decode_base64(text).unwrap_or_default(),
            ClipTransform::EncodeBase64 => base64::engine::general_purpose::STANDARD.encode(text),
            ClipTransform::HashSha256 => extra::sha256_hex(text.as_bytes()),
            ClipTransform::InspectUuid => extra::inspect_uuid_or_ulid(text).unwrap_or_default(),
            ClipTransform::ExplainCron => extra::explain_cron(text).unwrap_or_default(),
            ClipTransform::CurlToJson => extra::curl_to_json(text).unwrap_or_default(),
            ClipTransform::TableToMarkdown => extra::table_to_markdown(text).unwrap_or_default(),
            ClipTransform::TableToJson => extra::table_to_json(text).unwrap_or_default(),
            ClipTransform::MaskSecrets => extra::mask_secrets(text).unwrap_or_default(),
            ClipTransform::UnixTimestampToDate => unix_timestamp_to_date(text).unwrap_or_default(),
            ClipTransform::ExtractUrls => extract_urls(text).join(line_ending(text)),
            ClipTransform::ExtractEmails => extract_emails(text).join(line_ending(text)),
            ClipTransform::ColorToHsl => color_to_hsl(text).unwrap_or_default(),
            ClipTransform::CleanUrl => clean_url(text),
            ClipTransform::UrlWithoutQuery => url_without_query(text),
            ClipTransform::UrlDecode => percent_decode(text),
            ClipTransform::UrlDomain => url_domain(text),
            ClipTransform::UrlPath => extra::url_path(text).unwrap_or_default(),
            ClipTransform::UrlToMarkdown => url_to_markdown(text),
            ClipTransform::UrlToHtml => url_to_html(text),
            ClipTransform::UrlToCurl => extra::url_to_curl(text),
            ClipTransform::UrlDefang => extra::url_defang(text),
            ClipTransform::UrlRefang => extra::url_refang(text).unwrap_or_default(),
            ClipTransform::UrlQueryToJson => url_query_to_json(text).unwrap_or_default(),
            ClipTransform::FileFullPaths => text.trim().trim_matches('"').to_string(),
            ClipTransform::FileQuotedPaths => file_quoted_paths(text),
            ClipTransform::FileForwardSlashes => text.trim().trim_matches('"').replace('\\', "/"),
            ClipTransform::FileWslPath => extra::file_wsl_path(text).unwrap_or_default(),
            ClipTransform::FileNamesOnly => file_names_only(text),
        }
    }
}

/// Applies multiple transforms in canonical pipeline order. Returns `None` if
/// any step fails to produce non-empty output so an empty/failed transform
/// never silently copies the unchanged original.
pub(crate) fn apply_chain(
    text: &str,
    transforms: &[ClipTransform],
    marks: &crate::markdown::Marks,
) -> Option<String> {
    if transforms.is_empty() {
        return None;
    }
    let mut ordered: Vec<ClipTransform> = transforms.to_vec();
    ordered.sort_by_key(|t| t.pipeline_order());
    ordered.dedup();
    let mut out = text.to_string();
    for tr in ordered {
        let next = tr.apply(&out, marks);
        if next.is_empty() {
            return None;
        }
        out = next;
    }
    Some(out)
}

/// Non-text actions for Image items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImageAction {
    CopyAsFile,
    CopyBase64DataUrl,
    CopyMarkdownDataUrl,
    CopyCompressedJpeg,
    CopyCompressedWebp,
    CopyResized,
    CopyRotated90,
    CopyTrimmedBorders,
    CopyStrippedPng,
    ReadTextAgain,
}

impl ImageAction {
    pub(super) fn icon(self) -> Icon {
        match self {
            ImageAction::CopyAsFile => Icon::File,
            ImageAction::CopyBase64DataUrl => Icon::Code,
            ImageAction::CopyMarkdownDataUrl => Icon::Text,
            ImageAction::CopyCompressedJpeg
            | ImageAction::CopyCompressedWebp
            | ImageAction::CopyResized => Icon::Image,
            ImageAction::CopyTrimmedBorders => Icon::Edit,
            ImageAction::CopyStrippedPng => Icon::Lock,
            ImageAction::CopyRotated90 | ImageAction::ReadTextAgain => Icon::Refresh,
        }
    }
}

/// OS / content actions for File items and copied text paths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileAction {
    RevealInExplorer,
    OpenFile,
    OpenInEditor,
    OpenInTerminal,
    CopyContents,
    CopyFileHash,
    CopyFileMeta,
}

impl FileAction {
    pub(super) fn icon(self) -> Icon {
        match self {
            FileAction::RevealInExplorer => Icon::Folder,
            FileAction::OpenFile => Icon::Open,
            FileAction::OpenInEditor | FileAction::OpenInTerminal => Icon::Code,
            FileAction::CopyContents => Icon::Text,
            FileAction::CopyFileHash => Icon::Lock,
            FileAction::CopyFileMeta => Icon::Info,
        }
    }
}

/// What a quick pill or grouped menu entry executes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuAction {
    Transform(ClipTransform),
    Image(ImageAction),
    File(FileAction),
    OpenLink,
    OpenLinkPrivate,
    ShowQrCode,
    PasteAsKeystrokes,
    AppendToNewest,
    CopyImageText,
}

impl MenuAction {
    pub(super) fn icon(self) -> Icon {
        match self {
            MenuAction::Transform(t) => t.icon(),
            MenuAction::Image(a) => a.icon(),
            MenuAction::File(a) => a.icon(),
            MenuAction::OpenLink => Icon::Browser,
            MenuAction::OpenLinkPrivate => Icon::Lock,
            MenuAction::ShowQrCode => Icon::Grid,
            MenuAction::PasteAsKeystrokes => Icon::Keyboard,
            MenuAction::AppendToNewest => Icon::Add,
            MenuAction::CopyImageText => Icon::Text,
        }
    }
}

/// One grouped entry in the Copy/Paste split-button menu.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct TextShape {
    pub(super) group: ShapeGroup,
    pub(super) action: MenuAction,
    pub(super) name: String,
    /// Short preview of the output, shown quietly at the far end.
    pub(super) preview: String,
}

/// One quick 1-click pill shown above the preview divider (at most 2).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct QuickPill {
    pub(super) group: ShapeGroup,
    pub(super) action: MenuAction,
    pub(super) label: String,
    /// Emphasised with the group's accent tint for the #1 contextual action.
    pub(super) primary: bool,
}

/// Cached contextual menu and quick pills for one selected item.
#[derive(Clone, Debug)]
pub(super) struct ItemActions {
    pub(super) item_id: u64,
    pub(super) text: Arc<str>,
    pub(super) has_ocr: bool,
    pub(super) marks: crate::markdown::Marks,
    pub(super) shapes: Vec<TextShape>,
    pub(super) quick_pills: Vec<QuickPill>,
}

// ----- Pure text / URL / code / Arabic / file transform helpers ----------------

/// Preserves Windows (`\r\n`) or Unix (`\n`) line endings from `text`.
fn line_ending(text: &str) -> &'static str {
    if text.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

/// Joins lines using `text`'s original line ending and preserves a trailing
/// newline when `text` ended with one.
fn join_preserving_endings<S: AsRef<str>>(text: &str, lines: &[S]) -> String {
    let sep = line_ending(text);
    let mut out = lines
        .iter()
        .map(AsRef::as_ref)
        .collect::<Vec<_>>()
        .join(sep);
    if text.ends_with('\n') && !out.is_empty() {
        out.push_str(sep);
    }
    out
}

/// The lines of `text` one after the other, without the empty ones.
fn one_line(text: &str) -> String {
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    lines.collect::<Vec<_>>().join(" ")
}

/// Collapses runs of horizontal whitespace within each line to a single space.
fn collapse_spaces(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    join_preserving_endings(text, &lines)
}

/// Drops empty / whitespace-only lines while preserving line endings.
fn remove_empty_lines(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    join_preserving_endings(text, &lines)
}

/// Removes duplicate lines while preserving first-seen order and line endings.
fn deduplicate_lines(text: &str) -> String {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for line in text.lines() {
        if seen.insert(line) {
            out.push(line);
        }
    }
    join_preserving_endings(text, &out)
}

/// Sorts lines alphabetically (case-insensitive tie-broken by original text)
/// using a cached key so large texts sort quickly.
fn sort_lines(text: &str) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    lines.sort_by_cached_key(|line| (line.to_lowercase(), *line));
    join_preserving_endings(text, &lines)
}

/// Prefixes each non-empty line with `- ` while preserving line endings.
fn bullet_list(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            let trimmed = line.trim_start();
            if trimmed.is_empty() || trimmed.starts_with("- ") {
                line.to_string()
            } else {
                format!("- {trimmed}")
            }
        })
        .collect();
    join_preserving_endings(text, &lines)
}

fn title_case(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut start_of_word = true;
    for ch in text.chars() {
        if ch.is_alphabetic() {
            if start_of_word {
                out.extend(ch.to_uppercase());
                start_of_word = false;
            } else {
                out.extend(ch.to_lowercase());
            }
        } else {
            out.push(ch);
            start_of_word = !ch.is_alphanumeric() && ch != '\'' && ch != '\u{2019}';
        }
    }
    out
}

/// Splits an identifier or short phrase into lowercase words.
fn split_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut prev_lower = false;
    for ch in text.trim().chars() {
        if ch.is_alphanumeric() {
            if prev_lower && ch.is_uppercase() && !cur.is_empty() {
                words.push(cur.to_lowercase());
                cur.clear();
            }
            cur.push(ch);
            prev_lower = ch.is_lowercase();
        } else if !cur.is_empty() {
            words.push(cur.to_lowercase());
            cur.clear();
            prev_lower = false;
        } else {
            prev_lower = false;
        }
    }
    if !cur.is_empty() {
        words.push(cur.to_lowercase());
    }
    words
}

fn is_short_identifier_candidate(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.len() > 64 || trimmed.contains('\n') || !trimmed.is_ascii() {
        return false;
    }
    if trimmed.contains("://") || trimmed.contains('@') || trimmed.contains('\\') {
        return false;
    }
    let words = split_words(trimmed);
    (2..=6).contains(&words.len())
}

fn to_camel_case(text: &str) -> String {
    let words = split_words(text);
    let mut out = String::new();
    for (i, w) in words.iter().enumerate() {
        if i == 0 {
            out.push_str(w);
        } else {
            let mut chars = w.chars();
            if let Some(first) = chars.next() {
                out.extend(first.to_uppercase());
                out.push_str(chars.as_str());
            }
        }
    }
    out
}

fn to_separated_case(text: &str, sep: char) -> String {
    let words = split_words(text);
    let mut out = String::new();
    for (i, w) in words.iter().enumerate() {
        if i > 0 {
            out.push(sep);
        }
        out.push_str(w);
    }
    out
}

/// Strips HTML tags (dropping `<style>`/`<script>` contents, preserving table
/// rows as tab-separated columns including empty cells, and separating block
/// elements with newlines) and decodes named + numeric HTML entities in one pass.
fn strip_html(text: &str) -> String {
    static NON_CONTENT_RE: OnceLock<regex::Regex> = OnceLock::new();
    static TR_RE: OnceLock<regex::Regex> = OnceLock::new();
    static CELL_END_RE: OnceLock<regex::Regex> = OnceLock::new();
    static BLOCK_TAG_RE: OnceLock<regex::Regex> = OnceLock::new();
    static ANY_TAG_RE: OnceLock<regex::Regex> = OnceLock::new();
    let non_content_re = NON_CONTENT_RE.get_or_init(|| {
        regex::Regex::new(r"(?is)<(style|script)\b[^>]*>.*?</(?:style|script)>")
            .expect("valid regex")
    });
    let tr_re = TR_RE
        .get_or_init(|| regex::Regex::new(r"(?is)<tr\b[^>]*>(.*?)</tr>").expect("valid regex"));
    let cell_re =
        CELL_END_RE.get_or_init(|| regex::Regex::new(r"(?is)</(?:td|th)>").expect("valid regex"));
    let block_re = BLOCK_TAG_RE.get_or_init(|| {
        regex::Regex::new(
            r"(?is)</?(?:p|div|br|li|tr|dt|dd|h[1-6]|section|article|header|footer|blockquote|pre|ul|ol|table)\b[^>]*>",
        )
        .expect("valid regex")
    });
    let any_re = ANY_TAG_RE.get_or_init(|| regex::Regex::new(r"(?s)<[^>]+>").expect("valid regex"));
    let without_style = non_content_re.replace_all(text, "\n");
    // Flatten multi-line source inside `<tr>...</tr>` onto one row so cells on
    // separate lines stay tab-separated on the same row.
    let flat_rows = tr_re.replace_all(&without_style, |caps: &regex::Captures<'_>| {
        let inner = caps[1].replace(['\r', '\n'], " ");
        format!("\n{inner}\n")
    });
    let with_cells = cell_re.replace_all(&flat_rows, "\t");
    let with_gaps = block_re.replace_all(&with_cells, "\n");
    let stripped = any_re.replace_all(&with_gaps, "");
    let decoded = decode_html_entities_once(&stripped);
    let sep = line_ending(text);
    decoded
        .lines()
        .filter_map(|l| {
            if l.contains('\t') {
                let mut cells: Vec<String> = l
                    .split('\t')
                    .map(|cell| cell.split_whitespace().collect::<Vec<_>>().join(" "))
                    .collect();
                // Drop only the trailing empty slot caused by `</td>` right
                // before `</tr>`, keeping interior empty cells aligned.
                if cells.last().is_some_and(String::is_empty) {
                    cells.pop();
                }
                if cells.iter().any(|c| !c.is_empty()) {
                    Some(cells.join("\t"))
                } else {
                    None
                }
            } else {
                let clean = l.split_whitespace().collect::<Vec<_>>().join(" ");
                (!clean.is_empty()).then_some(clean)
            }
        })
        .collect::<Vec<_>>()
        .join(sep)
}

fn decode_html_entities_once(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp..];
        if let Some(semi) = after.bytes().take(12).position(|b| b == b';') {
            let entity = &after[..=semi];
            if let Some(ch) = decode_numeric_entity(entity) {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
            if let Some(rep) = decode_named_entity(entity) {
                out.push_str(rep);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = &after[1..];
    }
    out.push_str(rest);
    out
}

fn decode_named_entity(entity: &str) -> Option<&'static str> {
    Some(match entity {
        "&amp;" => "&",
        "&lt;" => "<",
        "&gt;" => ">",
        "&quot;" => "\"",
        "&apos;" => "'",
        "&nbsp;" => " ",
        "&mdash;" => "—",
        "&ndash;" => "–",
        "&rsquo;" => "’",
        "&lsquo;" => "‘",
        "&rdquo;" => "”",
        "&ldquo;" => "“",
        "&hellip;" => "…",
        "&copy;" => "©",
        _ => return None,
    })
}

fn decode_numeric_entity(entity: &str) -> Option<char> {
    let inner = entity.strip_prefix("&#")?.strip_suffix(';')?;
    let code = if let Some(hex) = inner.strip_prefix(['x', 'X']) {
        u32::from_str_radix(hex, 16).ok()?
    } else {
        inner.parse::<u32>().ok()?
    };
    if code == 0 {
        return None;
    }
    char::from_u32(code)
}

fn looks_like_html(text: &str) -> bool {
    static HTML_RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = HTML_RE.get_or_init(|| {
        regex::Regex::new(
            r"(?i)<(div|span|p|a|br|ul|ol|li|h[1-6]|table|tr|td|th|strong|em|b|i|code|pre|html|body|section|article|header|footer)\b[^>]*>",
        )
        .expect("valid regex")
    });
    re.is_match(text)
}

fn has_arabic(text: &str) -> bool {
    text.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c))
}

fn is_tashkeel(c: char) -> bool {
    matches!(c, '\u{064B}'..='\u{065F}' | '\u{0670}')
}

/// Normalizes Arabic alef variants (`أ/إ/آ/ٱ` -> `ا`), removes tatweel (`ـ`),
/// and converts `ى` -> `ي`. Keeps `ة` intact so copied prose remains grammatical.
fn normalize_arabic(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            'أ' | 'إ' | 'آ' | 'ٱ' => out.push('ا'),
            'ى' => out.push('ي'),
            'ـ' => {}
            _ => out.push(c),
        }
    }
    out
}

fn remove_tashkeel(text: &str) -> String {
    text.chars().filter(|&c| !is_tashkeel(c)).collect()
}

fn arabic_to_latin_digits(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
            '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8),
            _ => c,
        })
        .collect()
}

fn latin_to_arabic_digits(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '0'..='9' => char::from_u32('٠' as u32 + (c as u32 - '0' as u32)).unwrap_or(c),
            _ => c,
        })
        .collect()
}

fn markdown_code_block(text: &str) -> String {
    let lang = if crate::json::tidy(text).is_some() {
        "json".to_string()
    } else {
        crate::code_colors::language_label(text)
            .map(|l| l.to_ascii_lowercase())
            .unwrap_or_default()
    };
    let trimmed = text.trim_matches(['\r', '\n']);
    let fence = if trimmed.contains("```") {
        "````"
    } else {
        "```"
    };
    let sep = line_ending(text);
    format!("{fence}{lang}{sep}{trimmed}{sep}{fence}")
}

/// Decodes a JWT's payload into pretty JSON.
fn decode_jwt(text: &str) -> Option<String> {
    let token = text.trim();
    if token.len() < 24 || token.contains(char::is_whitespace) {
        return None;
    }
    let mut parts = token.split('.');
    let header_b64 = parts.next()?;
    let payload_b64 = parts.next()?;
    let _sig = parts.next()?;
    if parts.next().is_some() || !header_b64.starts_with("eyJ") || !payload_b64.starts_with("eyJ") {
        return None;
    }
    let engine = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let payload_bytes = engine.decode(payload_b64).ok()?;
    let payload_str = std::str::from_utf8(&payload_bytes).ok()?;
    crate::json::tidy(payload_str)
}

/// Decodes a standalone Base64 string into printable UTF-8 text.
fn decode_base64(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.len() < 8
        || trimmed.len() > 64 * 1024
        || trimmed.contains(char::is_whitespace)
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=' | b'-' | b'_'))
    {
        return None;
    }
    let has_b64_signal = trimmed.ends_with('=')
        || trimmed.contains(['+', '/', '-', '_'])
        || (trimmed.len() >= 16 && trimmed.len().is_multiple_of(4));
    if !has_b64_signal {
        return None;
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(trimmed)
        .or_else(|_| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(trimmed))
        .ok()?;
    let decoded = String::from_utf8(bytes).ok()?;
    if decoded.is_empty()
        || decoded == trimmed
        || decoded
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return None;
    }
    Some(decoded)
}

/// Converts a 10-digit (seconds) or 13-digit (milliseconds) Unix timestamp
/// between 2000-01-01 and 2100-01-01 into ISO-8601 UTC text.
fn unix_timestamp_to_date(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if !(trimmed.len() == 10 || trimmed.len() == 13) || !trimmed.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let raw: i64 = trimmed.parse().ok()?;
    let secs = if trimmed.len() == 13 { raw / 1000 } else { raw };
    if !(946_684_800..=4_102_444_800).contains(&secs) {
        return None;
    }
    let dt = chrono::DateTime::from_timestamp(secs, 0)?;
    Some(dt.format("%Y-%m-%d %H:%M:%S UTC").to_string())
}

/// Extracts URLs from text, preserving balanced parentheses (such as
/// `Rust_(film)`) and stripping trailing ASCII and Arabic punctuation.
fn extract_urls(text: &str) -> Vec<String> {
    static URL_RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = URL_RE
        .get_or_init(|| regex::Regex::new(r#"https?://[^\s<>"'\[\]{}]+"#).expect("valid regex"));
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for m in re.find_iter(text) {
        let mut u = m
            .as_str()
            .trim_end_matches(['.', ',', ';', ':', '!', '?', '،', '؛', '؟']);
        // Strip unmatched trailing ')' in O(n) so `(https://example.com)` works
        // while `https://en.wikipedia.org/wiki/Rust_(film)` stays intact.
        let opens = u.bytes().filter(|&b| b == b'(').count();
        let mut closes = u.bytes().filter(|&b| b == b')').count();
        while u.ends_with(')') && closes > opens {
            u = &u[..u.len() - 1];
            closes -= 1;
        }
        u = u.trim_end_matches(['.', ',', ';', ':', '!', '?', '،', '؛', '؟']);
        if !u.is_empty() && seen.insert(u.to_string()) {
            out.push(u.to_string());
        }
    }
    out
}

fn extract_emails(text: &str) -> Vec<String> {
    static EMAIL_RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = EMAIL_RE.get_or_init(|| {
        regex::Regex::new(r"[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}").expect("valid regex")
    });
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for m in re.find_iter(text) {
        let e = m.as_str();
        if seen.insert(e.to_ascii_lowercase()) {
            out.push(e.to_string());
        }
    }
    out
}

fn color_to_hsl(text: &str) -> Option<String> {
    let color = super::view::color_in(text)?;
    let r = color.r() as f32 / 255.0;
    let g = color.g() as f32 / 255.0;
    let b = color.b() as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    let (h, s) = if d.abs() < f32::EPSILON {
        (0.0, 0.0)
    } else {
        let s = d / (1.0 - (2.0 * l - 1.0).abs());
        let h = if (max - r).abs() < f32::EPSILON {
            60.0 * (((g - b) / d).rem_euclid(6.0))
        } else if (max - g).abs() < f32::EPSILON {
            60.0 * (((b - r) / d) + 2.0)
        } else {
            60.0 * (((r - g) / d) + 4.0)
        };
        (h, s)
    };
    Some(format!(
        "hsl({}, {}%, {}%)",
        h.round() as u32 % 360,
        (s * 100.0).round() as u32,
        (l * 100.0).round() as u32
    ))
}

// ----- URL helpers -------------------------------------------------------------

/// Globally unambiguous tracking query parameters.
const GLOBAL_TRACKING_PARAMS: &[&str] = &[
    "fbclid", "gclid", "dclid", "msclkid", "yclid", "ttclid", "igshid", "mc_cid", "mc_eid",
    "_hsenc", "_hsmi", "mkt_tok", "s_cid",
];

fn is_tracking_param(host: &str, key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    if lower.starts_with("utm_") || GLOBAL_TRACKING_PARAMS.contains(&lower.as_str()) {
        return true;
    }
    let host = host.to_ascii_lowercase();
    let is_host = |d: &str| host == d || host.ends_with(&format!(".{d}"));
    match lower.as_str() {
        // `si` and `feature` are tracking/share tokens on YouTube & Spotify,
        // NOT generic query params on arbitrary sites.
        "si" => is_host("youtube.com") || is_host("youtu.be") || is_host("spotify.com"),
        "feature" => is_host("youtube.com") || is_host("youtu.be"),
        "ref" | "ref_src" | "ref_url" => {
            is_host("amazon.com")
                || is_host("amazon.eg")
                || is_host("amazon.sa")
                || is_host("amazon.ae")
                || is_host("amazon.co.uk")
                || is_host("twitter.com")
                || is_host("x.com")
                || is_host("reddit.com")
                || is_host("producthunt.com")
        }
        "spm" => is_host("aliexpress.com") || is_host("alibaba.com") || is_host("taobao.com"),
        _ => false,
    }
}

/// Removes tracking query parameters (globally safe ones everywhere, plus
/// site-specific ones like `si`/`feature`/`ref` only on known domains).
fn clean_url(url: &str) -> String {
    let trimmed = url.trim();
    let host = super::view::domain(trimmed);
    let (before_frag, frag) = match trimmed.split_once('#') {
        Some((b, f)) => (b, Some(f)),
        None => (trimmed, None),
    };
    let Some((base, query)) = before_frag.split_once('?') else {
        return trimmed.to_string();
    };
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .filter(|pair| {
            let key = pair.split('=').next().unwrap_or("");
            !is_tracking_param(host, key)
        })
        .collect();
    let mut out = base.to_string();
    if !kept.is_empty() {
        out.push('?');
        out.push_str(&kept.join("&"));
    }
    if let Some(f) = frag {
        out.push('#');
        out.push_str(f);
    }
    out
}

fn url_without_query(url: &str) -> String {
    let trimmed = url.trim();
    trimmed
        .split(['?', '#'])
        .next()
        .unwrap_or(trimmed)
        .to_string()
}

/// Percent-decodes `%XX` sequences where both characters are strict ASCII hex
/// digits (rejecting invalid sequences like `%+5`), preserving outer spaces.
fn percent_decode_raw(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
        {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| input.to_string())
}

fn percent_decode(input: &str) -> String {
    percent_decode_raw(input.trim())
}

fn url_domain(url: &str) -> String {
    super::view::domain(url).to_string()
}

fn url_to_markdown(url: &str) -> String {
    let trimmed = url.trim();
    let host = super::view::domain(trimmed);
    let label = if host.is_empty() { trimmed } else { host };
    format!("[{label}]({trimmed})")
}

fn escape_html_attr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
    out
}

fn url_to_html(url: &str) -> String {
    let trimmed = url.trim();
    let host = super::view::domain(trimmed);
    let label = if host.is_empty() { trimmed } else { host };
    format!(
        "<a href=\"{}\">{}</a>",
        escape_html_attr(trimmed),
        escape_html_attr(label)
    )
}

/// Converts URL query params to pretty JSON, preserving parameter order,
/// preserving edge spaces in decoded values, and collecting repeated parameter
/// names into JSON arrays instead of dropping earlier values.
fn url_query_to_json(url: &str) -> Option<String> {
    let trimmed = url.trim();
    let before_frag = trimmed.split('#').next().unwrap_or(trimmed);
    let (_, query) = before_frag.split_once('?')?;
    let mut entries: Vec<(String, Vec<String>)> = Vec::new();
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let key = percent_decode_raw(&k.replace('+', " "));
        let val = percent_decode_raw(&v.replace('+', " "));
        if let Some((_, vals)) = entries.iter_mut().find(|(ek, _)| ek == &key) {
            vals.push(val);
        } else {
            entries.push((key, vec![val]));
        }
    }
    if entries.is_empty() {
        return None;
    }
    let mut out = String::from("{\n");
    for (i, (k, vals)) in entries.iter().enumerate() {
        if i > 0 {
            out.push_str(",\n");
        }
        out.push_str("  ");
        out.push_str(&serde_json::to_string(k).ok()?);
        out.push_str(": ");
        if vals.len() == 1 {
            out.push_str(&serde_json::to_string(&vals[0]).ok()?);
        } else {
            out.push_str("[\n");
            for (j, v) in vals.iter().enumerate() {
                if j > 0 {
                    out.push_str(",\n");
                }
                out.push_str("    ");
                out.push_str(&serde_json::to_string(v).ok()?);
            }
            out.push_str("\n  ]");
        }
    }
    out.push_str("\n}");
    Some(out)
}

// ----- File & copied text-path helpers (ZERO disk I/O in UI thread!) -----------

fn file_quoted_paths(text: &str) -> String {
    let sep = line_ending(text);
    text.lines()
        .map(|l| l.trim().trim_matches('"'))
        .filter(|l| !l.is_empty())
        .map(|l| format!("\"{l}\""))
        .collect::<Vec<_>>()
        .join(sep)
}

fn file_names_only(text: &str) -> String {
    let sep = line_ending(text);
    text.lines()
        .map(|l| l.trim().trim_matches('"'))
        .filter(|l| !l.is_empty())
        .map(|l| {
            Path::new(l)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| l.to_string())
        })
        .collect::<Vec<_>>()
        .join(sep)
}

/// Max file size for "Copy file contents" (256 KB).
pub(crate) const MAX_FILE_CONTENTS_BYTES: u64 = 256 * 1024;

/// Pure-string check (zero disk I/O!) whether `path` looks like a directory:
/// ends with a separator or has no extension.
fn looks_like_dir_path(path: &Path) -> bool {
    let s = path.to_string_lossy();
    s.ends_with(['\\', '/']) || path.extension().is_none()
}

/// Pure-string check (zero disk I/O!) whether `path` has a known text file
/// extension suitable for "Copy file contents".
fn has_text_file_ext(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    matches!(
        ext.as_str(),
        "txt"
            | "md"
            | "json"
            | "yaml"
            | "yml"
            | "toml"
            | "xml"
            | "html"
            | "htm"
            | "css"
            | "js"
            | "ts"
            | "tsx"
            | "jsx"
            | "rs"
            | "py"
            | "go"
            | "java"
            | "c"
            | "cpp"
            | "h"
            | "hpp"
            | "cs"
            | "sql"
            | "sh"
            | "ps1"
            | "bat"
            | "cmd"
            | "csv"
            | "log"
            | "ini"
            | "cfg"
            | "conf"
            | "env"
            | "ftl"
            | "svg"
    )
}

/// Allowlist of passive document/media file types safe to offer as a one-click
/// "Open file" Quick Pill (never executables, shortcuts, scripts, or registry files).
fn is_safe_open_pill_ext(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "pdf"
            | "docx"
            | "doc"
            | "xlsx"
            | "xls"
            | "pptx"
            | "ppt"
            | "rtf"
            | "odt"
            | "ods"
            | "odp"
            | "epub"
            | "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "bmp"
            | "ico"
            | "mp4"
            | "mkv"
            | "mov"
            | "avi"
            | "webm"
            | "mp3"
            | "wav"
            | "flac"
            | "ogg"
            | "m4a"
    )
}

/// The path of a `Kind::Files` item (first line) or a copied text path
/// (`Kind::Text` where `view::path_in` matches). Zero disk I/O.
pub(crate) fn item_primary_path(it: &Item) -> Option<PathBuf> {
    match it.kind {
        Kind::Files => it
            .text
            .lines()
            .map(|l| l.trim().trim_matches('"'))
            .find(|l| !l.is_empty())
            .map(PathBuf::from),
        Kind::Text => super::view::path_in(&it.text).map(Path::to_path_buf),
        _ => None,
    }
}

/// Reads a text file (UTF-8, UTF-16 LE/BE with BOM, or lossy UTF-8 fallback)
/// up to `MAX_FILE_CONTENTS_BYTES`. Runs on the background thread.
fn read_text_file_contents(path: &Path) -> anyhow::Result<String> {
    let meta = std::fs::metadata(path)?;
    if !meta.is_file() {
        anyhow::bail!("{}", t!("error-not-a-file"));
    }
    if meta.len() > MAX_FILE_CONTENTS_BYTES {
        anyhow::bail!("{}", t!("error-file-too-large"));
    }
    let bytes = std::fs::read(path)?;
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let u16s: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        return Ok(String::from_utf16_lossy(&u16s));
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let u16s: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes(*c))
            .collect();
        return Ok(String::from_utf16_lossy(&u16s));
    }
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return Ok(String::from_utf8_lossy(rest).into_owned());
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

// ----- Preview string helper ---------------------------------------------------

/// The first letters of `text`, on one line, for a menu entry's quiet preview.
fn start_of(text: &str) -> String {
    const LETTERS: usize = 16;
    let start: String = text.chars().take(200).collect();
    let start = one_line(&start);
    if start.chars().count() <= LETTERS {
        return start;
    }
    let cut: String = start.chars().take(LETTERS).collect();
    format!("{}…", cut.trim_end())
}

/// Blends an RGBA image onto an opaque white background so saving/exporting
/// as JPEG never turns transparent pixels black.
pub(crate) fn flatten_rgba_to_rgb(img: &image::DynamicImage) -> image::RgbImage {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    image::RgbImage::from_fn(w, h, |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let alpha = a as u16;
        let inv = 255 - alpha;
        image::Rgb([
            ((r as u16 * alpha + 255 * inv) / 255) as u8,
            ((g as u16 * alpha + 255 * inv) / 255) as u8,
            ((b as u16 * alpha + 255 * inv) / 255) as u8,
        ])
    })
}

// ----- Contextual menu & quick-pills builders ----------------------------------

/// A longer text is offered in no other shape: looking for them would hold
/// the window up when it is selected.
const LONGEST_BYTES: usize = 128 * 1024;

/// Builds the grouped Copy/Paste menu entries and max-2 Quick Pills for `it`,
/// strictly filtered to actions relevant to `it`'s kind and content.
/// Performs ZERO disk I/O so selecting items on disconnected drives never blocks.
fn build_actions(it: &Item, marks: &crate::markdown::Marks) -> (Vec<TextShape>, Vec<QuickPill>) {
    let mut shapes = Vec::new();
    let mut pills: Vec<QuickPill> = Vec::new();

    let mut offer = |group: ShapeGroup, action: MenuAction, name: String, preview: String| {
        shapes.push(TextShape {
            group,
            action,
            name,
            preview,
        });
    };
    let mut add_pill = |group: ShapeGroup, action: MenuAction, label: String| {
        if pills.len() < 2 && !pills.iter().any(|p| p.action == action) {
            let primary = pills.is_empty();
            pills.push(QuickPill {
                group,
                action,
                label,
                primary,
            });
        }
    };

    match it.kind {
        Kind::Text => {
            if it.text.len() > LONGEST_BYTES {
                return (shapes, pills);
            }
            let text: &str = &it.text;
            let trimmed = text.trim();
            let has_outer_space = trimmed != text;

            // Copied file or folder path (e.g. `D:\project\src\main.rs` or `C:\Users\hp\Docs`)
            if let Some(path) = super::view::path_in(text) {
                let is_dir = looks_like_dir_path(path);
                let reveal_label = if is_dir {
                    t!("item-path-open-explorer")
                } else {
                    t!("item-path-reveal-explorer")
                };
                add_pill(
                    ShapeGroup::FileActions,
                    MenuAction::File(FileAction::RevealInExplorer),
                    reveal_label.clone(),
                );
                if is_dir {
                    add_pill(
                        ShapeGroup::FileActions,
                        MenuAction::File(FileAction::OpenInTerminal),
                        t!("item-file-open-terminal"),
                    );
                } else if has_text_file_ext(path) {
                    add_pill(
                        ShapeGroup::FileActions,
                        MenuAction::File(FileAction::CopyContents),
                        t!("item-file-copy-contents"),
                    );
                } else if is_safe_open_pill_ext(path) {
                    add_pill(
                        ShapeGroup::FileActions,
                        MenuAction::File(FileAction::OpenFile),
                        t!("item-file-open"),
                    );
                }

                offer(
                    ShapeGroup::FileActions,
                    MenuAction::File(FileAction::RevealInExplorer),
                    reveal_label,
                    String::new(),
                );
                if !is_dir {
                    offer(
                        ShapeGroup::FileActions,
                        MenuAction::File(FileAction::OpenFile),
                        t!("item-file-open"),
                        String::new(),
                    );
                }
                offer(
                    ShapeGroup::FileActions,
                    MenuAction::File(FileAction::OpenInTerminal),
                    t!("item-file-open-terminal"),
                    String::new(),
                );
                if let Some((editor_name, _)) = extra::detected_editor() {
                    offer(
                        ShapeGroup::FileActions,
                        MenuAction::File(FileAction::OpenInEditor),
                        t!("item-file-open-editor", editor = *editor_name),
                        String::new(),
                    );
                }
                if !is_dir && has_text_file_ext(path) {
                    offer(
                        ShapeGroup::FileActions,
                        MenuAction::File(FileAction::CopyContents),
                        t!("item-file-copy-contents"),
                        String::new(),
                    );
                }
                if !is_dir {
                    offer(
                        ShapeGroup::FileActions,
                        MenuAction::File(FileAction::CopyFileHash),
                        t!("item-file-copy-hash"),
                        "SHA-256".into(),
                    );
                }
                offer(
                    ShapeGroup::FileActions,
                    MenuAction::File(FileAction::CopyFileMeta),
                    t!("item-file-copy-meta"),
                    String::new(),
                );
                if trimmed.contains('\\') {
                    offer(
                        ShapeGroup::FilePaths,
                        MenuAction::Transform(ClipTransform::FileForwardSlashes),
                        t!("item-file-copy-slashes"),
                        "/".into(),
                    );
                }
                if let Some(wsl) = extra::file_wsl_path(text) {
                    offer(
                        ShapeGroup::FilePaths,
                        MenuAction::Transform(ClipTransform::FileWslPath),
                        t!("item-file-copy-wsl"),
                        start_of(&wsl),
                    );
                }
                offer(
                    ShapeGroup::FilePaths,
                    MenuAction::Transform(ClipTransform::FileQuotedPaths),
                    t!("item-file-copy-quoted"),
                    start_of(&file_quoted_paths(text)),
                );
                let name_only = file_names_only(text);
                if name_only != trimmed {
                    offer(
                        ShapeGroup::FilePaths,
                        MenuAction::Transform(ClipTransform::FileNamesOnly),
                        t!("item-file-copy-names", count = 1),
                        start_of(&name_only),
                    );
                }
                if has_outer_space {
                    offer(
                        ShapeGroup::Cleanup,
                        MenuAction::Transform(ClipTransform::Trim),
                        t!("item-trim-whitespace"),
                        String::new(),
                    );
                }
                return (shapes, pills);
            }

            let tidied_json = crate::json::tidy(text);
            let is_json = tidied_json.is_some();
            let md_plain = crate::markdown::plain(text, marks);
            let has_md = md_plain != text;
            let html_plain = looks_like_html(text)
                .then(|| strip_html(text))
                .filter(|s| !s.is_empty() && s != trimmed);
            let is_code_clip = is_json || super::view::is_code(it);

            if is_json {
                // Strictly JSON & Code options — no UPPERCASE/lowercase/Arabic noise.
                if let Some(tidied) = tidied_json.as_deref() {
                    if tidied != trimmed {
                        let count = tidied.lines().count();
                        let preview = t!("item-shape-lines", count = count);
                        offer(
                            ShapeGroup::FormatConvert,
                            MenuAction::Transform(ClipTransform::TidyJson),
                            t!("item-shape-json"),
                            preview,
                        );
                        add_pill(
                            ShapeGroup::FormatConvert,
                            MenuAction::Transform(ClipTransform::TidyJson),
                            t!("item-shape-json"),
                        );
                    }
                }
                if let Some(minified) = crate::json::minify(text) {
                    if minified != trimmed {
                        offer(
                            ShapeGroup::FormatConvert,
                            MenuAction::Transform(ClipTransform::MinifyJson),
                            t!("item-shape-minify-json"),
                            start_of(&minified),
                        );
                        add_pill(
                            ShapeGroup::FormatConvert,
                            MenuAction::Transform(ClipTransform::MinifyJson),
                            t!("item-shape-minify-json"),
                        );
                    }
                }
                if let Some(yaml) = crate::json::to_yaml(text) {
                    offer(
                        ShapeGroup::FormatConvert,
                        MenuAction::Transform(ClipTransform::JsonToYaml),
                        t!("item-shape-json-yaml"),
                        start_of(&yaml),
                    );
                }
                offer(
                    ShapeGroup::FormatConvert,
                    MenuAction::Transform(ClipTransform::MarkdownCodeBlock),
                    t!("item-shape-code-block"),
                    "```json".into(),
                );
                add_pill(
                    ShapeGroup::FormatConvert,
                    MenuAction::Transform(ClipTransform::MarkdownCodeBlock),
                    t!("item-shape-code-block-short", lang = "json"),
                );
                if has_outer_space {
                    offer(
                        ShapeGroup::Cleanup,
                        MenuAction::Transform(ClipTransform::Trim),
                        t!("item-trim-whitespace"),
                        String::new(),
                    );
                }
                if let Some(masked) = extra::mask_secrets(text) {
                    offer(
                        ShapeGroup::Cleanup,
                        MenuAction::Transform(ClipTransform::MaskSecrets),
                        t!("item-shape-mask-secrets"),
                        start_of(&masked),
                    );
                }
                offer(
                    ShapeGroup::Developer,
                    MenuAction::Transform(ClipTransform::EscapeJsonString),
                    t!("item-shape-escape-json"),
                    start_of(&crate::json::escape_string(text)),
                );
                if text.len() <= 4096 {
                    let b64 = base64::engine::general_purpose::STANDARD.encode(text);
                    offer(
                        ShapeGroup::Developer,
                        MenuAction::Transform(ClipTransform::EncodeBase64),
                        t!("item-shape-encode-base64"),
                        start_of(&b64),
                    );
                    offer(
                        ShapeGroup::Developer,
                        MenuAction::Transform(ClipTransform::HashSha256),
                        t!("item-shape-sha256"),
                        start_of(&extra::sha256_hex(text.as_bytes())),
                    );
                }
                if trimmed.chars().count() <= crate::paste::MAX_KEYSTROKE_CHARS {
                    offer(
                        ShapeGroup::Developer,
                        MenuAction::PasteAsKeystrokes,
                        t!("item-paste-keystrokes"),
                        String::new(),
                    );
                }
            } else if is_code_clip {
                // Strictly Code options (plus Strip HTML / Strip Markdown / cURL /
                // Mask Secrets when detected on code snippets).
                let lang = crate::code_colors::language_label(text)
                    .map(|l| l.to_ascii_lowercase())
                    .unwrap_or_else(|| "code".into());
                if let Some(curl_json) = extra::curl_to_json(text) {
                    add_pill(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::CurlToJson),
                        t!("item-shape-curl-json"),
                    );
                    offer(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::CurlToJson),
                        t!("item-shape-curl-json"),
                        t!("item-shape-lines", count = curl_json.lines().count()),
                    );
                }
                offer(
                    ShapeGroup::FormatConvert,
                    MenuAction::Transform(ClipTransform::MarkdownCodeBlock),
                    t!("item-shape-code-block"),
                    format!("```{lang}"),
                );
                if let Some(masked) = extra::mask_secrets(text) {
                    offer(
                        ShapeGroup::Cleanup,
                        MenuAction::Transform(ClipTransform::MaskSecrets),
                        t!("item-shape-mask-secrets"),
                        start_of(&masked),
                    );
                }
                if let Some(plain) = &html_plain {
                    add_pill(
                        ShapeGroup::Cleanup,
                        MenuAction::Transform(ClipTransform::StripHtml),
                        t!("item-shape-strip-html"),
                    );
                    offer(
                        ShapeGroup::Cleanup,
                        MenuAction::Transform(ClipTransform::StripHtml),
                        t!("item-shape-strip-html"),
                        start_of(plain),
                    );
                }
                if has_md {
                    add_pill(
                        ShapeGroup::Cleanup,
                        MenuAction::Transform(ClipTransform::StripMarkdown),
                        t!("details-strip-markdown"),
                    );
                    offer(
                        ShapeGroup::Cleanup,
                        MenuAction::Transform(ClipTransform::StripMarkdown),
                        t!("item-strip-markdown"),
                        start_of(&md_plain),
                    );
                }
                add_pill(
                    ShapeGroup::FormatConvert,
                    MenuAction::Transform(ClipTransform::MarkdownCodeBlock),
                    t!("item-shape-code-block-short", lang = lang),
                );
                if has_outer_space {
                    offer(
                        ShapeGroup::Cleanup,
                        MenuAction::Transform(ClipTransform::Trim),
                        t!("item-trim-whitespace"),
                        String::new(),
                    );
                    add_pill(
                        ShapeGroup::Cleanup,
                        MenuAction::Transform(ClipTransform::Trim),
                        t!("details-trim-whitespace"),
                    );
                }
                if trimmed.contains('\n') && text.lines().any(|l| l.trim().is_empty()) {
                    let no_empty = remove_empty_lines(text);
                    offer(
                        ShapeGroup::Cleanup,
                        MenuAction::Transform(ClipTransform::RemoveEmptyLines),
                        t!("item-shape-remove-empty"),
                        t!("item-shape-lines", count = no_empty.lines().count()),
                    );
                }
                let joined = one_line(text);
                if trimmed.contains('\n') && !joined.is_empty() {
                    offer(
                        ShapeGroup::FormatConvert,
                        MenuAction::Transform(ClipTransform::OneLine),
                        t!("item-shape-one-line"),
                        start_of(&joined),
                    );
                }
                if let Some(unescaped) = crate::json::unescape_string(text) {
                    offer(
                        ShapeGroup::Developer,
                        MenuAction::Transform(ClipTransform::UnescapeJsonString),
                        t!("item-shape-unescape-json"),
                        start_of(&unescaped),
                    );
                }
                offer(
                    ShapeGroup::Developer,
                    MenuAction::Transform(ClipTransform::EscapeJsonString),
                    t!("item-shape-escape-json"),
                    start_of(&crate::json::escape_string(text)),
                );
                if text.len() <= 4096 {
                    let b64 = base64::engine::general_purpose::STANDARD.encode(text);
                    offer(
                        ShapeGroup::Developer,
                        MenuAction::Transform(ClipTransform::EncodeBase64),
                        t!("item-shape-encode-base64"),
                        start_of(&b64),
                    );
                    offer(
                        ShapeGroup::Developer,
                        MenuAction::Transform(ClipTransform::HashSha256),
                        t!("item-shape-sha256"),
                        start_of(&extra::sha256_hex(text.as_bytes())),
                    );
                }
                if trimmed.chars().count() <= crate::paste::MAX_KEYSTROKE_CHARS {
                    offer(
                        ShapeGroup::Developer,
                        MenuAction::PasteAsKeystrokes,
                        t!("item-paste-keystrokes"),
                        String::new(),
                    );
                }
            } else {
                // Plain / Markdown / Arabic / Smart-detected Text
                let jwt = decode_jwt(text);
                let ts = unix_timestamp_to_date(text);
                let uuid_info = extra::inspect_uuid_or_ulid(text);
                let cron_info = extra::explain_cron(text);
                let curl_json = extra::curl_to_json(text);
                let refanged = extra::url_refang(text);
                let md_table = extra::table_to_markdown(text);
                let json_table = if md_table.is_some() {
                    extra::table_to_json(text)
                } else {
                    None
                };
                let b64_dec = if jwt.is_none() && uuid_info.is_none() {
                    decode_base64(text)
                } else {
                    None
                };
                let hsl =
                    color_to_hsl(text).filter(|_| !trimmed.to_ascii_lowercase().starts_with("hsl"));

                // Priority Quick Pills (max 2)
                if jwt.is_some() {
                    add_pill(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::DecodeJwt),
                        t!("item-shape-decode-jwt"),
                    );
                }
                if curl_json.is_some() {
                    add_pill(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::CurlToJson),
                        t!("item-shape-curl-json"),
                    );
                }
                if refanged.is_some() {
                    add_pill(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::UrlRefang),
                        t!("item-shape-url-refang"),
                    );
                }
                if uuid_info.is_some() {
                    add_pill(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::InspectUuid),
                        t!("item-shape-inspect-uuid"),
                    );
                }
                if cron_info.is_some() {
                    add_pill(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::ExplainCron),
                        t!("item-shape-explain-cron"),
                    );
                }
                if md_table.is_some() {
                    add_pill(
                        ShapeGroup::FormatConvert,
                        MenuAction::Transform(ClipTransform::TableToMarkdown),
                        t!("item-shape-table-md"),
                    );
                }
                if ts.is_some() {
                    add_pill(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::UnixTimestampToDate),
                        t!("item-shape-unix-date"),
                    );
                }
                if b64_dec.is_some() {
                    add_pill(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::DecodeBase64),
                        t!("item-shape-decode-base64"),
                    );
                }
                if has_md {
                    add_pill(
                        ShapeGroup::Cleanup,
                        MenuAction::Transform(ClipTransform::StripMarkdown),
                        t!("details-strip-markdown"),
                    );
                }
                if html_plain.is_some() {
                    add_pill(
                        ShapeGroup::Cleanup,
                        MenuAction::Transform(ClipTransform::StripHtml),
                        t!("item-shape-strip-html"),
                    );
                }
                if has_outer_space {
                    add_pill(
                        ShapeGroup::Cleanup,
                        MenuAction::Transform(ClipTransform::Trim),
                        t!("details-trim-whitespace"),
                    );
                }

                // 1) Smart Detected (top priority when detected!)
                if let Some(payload) = &jwt {
                    offer(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::DecodeJwt),
                        t!("item-shape-decode-jwt"),
                        t!("item-shape-lines", count = payload.lines().count()),
                    );
                }
                if let Some(cj) = &curl_json {
                    offer(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::CurlToJson),
                        t!("item-shape-curl-json"),
                        t!("item-shape-lines", count = cj.lines().count()),
                    );
                }
                if let Some(clean_link) = &refanged {
                    offer(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::UrlRefang),
                        t!("item-shape-url-refang"),
                        start_of(clean_link),
                    );
                }
                if let Some(info) = &uuid_info {
                    offer(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::InspectUuid),
                        t!("item-shape-inspect-uuid"),
                        info.clone(),
                    );
                }
                if let Some(desc) = &cron_info {
                    offer(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::ExplainCron),
                        t!("item-shape-explain-cron"),
                        desc.clone(),
                    );
                }
                if let Some(tbl) = &md_table {
                    offer(
                        ShapeGroup::FormatConvert,
                        MenuAction::Transform(ClipTransform::TableToMarkdown),
                        t!("item-shape-table-md"),
                        t!("item-shape-lines", count = tbl.lines().count()),
                    );
                }
                if let Some(tbl_json) = &json_table {
                    offer(
                        ShapeGroup::FormatConvert,
                        MenuAction::Transform(ClipTransform::TableToJson),
                        t!("item-shape-table-json"),
                        t!("item-shape-lines", count = tbl_json.lines().count()),
                    );
                }
                if let Some(date) = &ts {
                    offer(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::UnixTimestampToDate),
                        t!("item-shape-unix-date"),
                        date.clone(),
                    );
                }
                if let Some(decoded) = &b64_dec {
                    offer(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::DecodeBase64),
                        t!("item-shape-decode-base64"),
                        start_of(decoded),
                    );
                }
                if let Some(hsl_val) = &hsl {
                    offer(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::ColorToHsl),
                        t!("item-shape-color-hsl"),
                        hsl_val.clone(),
                    );
                }
                let urls = extract_urls(text);
                if !urls.is_empty() && !(urls.len() == 1 && urls[0] == trimmed) {
                    offer(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::ExtractUrls),
                        t!("item-shape-extract-urls"),
                        t!("item-shape-count", count = urls.len()),
                    );
                }
                let emails = extract_emails(text);
                if !emails.is_empty() && !(emails.len() == 1 && emails[0] == trimmed) {
                    offer(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::ExtractEmails),
                        t!("item-shape-extract-emails"),
                        t!("item-shape-count", count = emails.len()),
                    );
                }
                if let Some(masked) = extra::mask_secrets(text) {
                    offer(
                        ShapeGroup::Smart,
                        MenuAction::Transform(ClipTransform::MaskSecrets),
                        t!("item-shape-mask-secrets"),
                        start_of(&masked),
                    );
                }

                // 2) Cleanup (line-aware so `\r\n` never causes false positives)
                if has_outer_space {
                    offer(
                        ShapeGroup::Cleanup,
                        MenuAction::Transform(ClipTransform::Trim),
                        t!("item-trim-whitespace"),
                        start_of(trimmed),
                    );
                }
                let collapsed = collapse_spaces(text);
                if collapsed != text && collapsed != trimmed {
                    offer(
                        ShapeGroup::Cleanup,
                        MenuAction::Transform(ClipTransform::CollapseSpaces),
                        t!("item-shape-collapse-spaces"),
                        start_of(&collapsed),
                    );
                }
                if trimmed.contains('\n') && text.lines().any(|l| l.trim().is_empty()) {
                    let no_empty = remove_empty_lines(text);
                    offer(
                        ShapeGroup::Cleanup,
                        MenuAction::Transform(ClipTransform::RemoveEmptyLines),
                        t!("item-shape-remove-empty"),
                        t!("item-shape-lines", count = no_empty.lines().count()),
                    );
                }
                if has_md {
                    offer(
                        ShapeGroup::Cleanup,
                        MenuAction::Transform(ClipTransform::StripMarkdown),
                        t!("item-strip-markdown"),
                        start_of(&md_plain),
                    );
                }
                if let Some(plain) = html_plain {
                    offer(
                        ShapeGroup::Cleanup,
                        MenuAction::Transform(ClipTransform::StripHtml),
                        t!("item-shape-strip-html"),
                        start_of(&plain),
                    );
                }

                // 3) Arabic (ONLY when text has Arabic characters)
                if has_arabic(text) {
                    let norm = normalize_arabic(text);
                    if norm != text {
                        offer(
                            ShapeGroup::Arabic,
                            MenuAction::Transform(ClipTransform::NormalizeArabic),
                            t!("item-shape-normalize-arabic"),
                            start_of(&norm),
                        );
                        add_pill(
                            ShapeGroup::Arabic,
                            MenuAction::Transform(ClipTransform::NormalizeArabic),
                            t!("item-shape-normalize-arabic"),
                        );
                    }
                    if text.chars().any(is_tashkeel) {
                        let stripped = remove_tashkeel(text);
                        offer(
                            ShapeGroup::Arabic,
                            MenuAction::Transform(ClipTransform::RemoveTashkeel),
                            t!("item-shape-remove-tashkeel"),
                            start_of(&stripped),
                        );
                    }
                    let latin_d = arabic_to_latin_digits(text);
                    if latin_d != text {
                        offer(
                            ShapeGroup::Arabic,
                            MenuAction::Transform(ClipTransform::ArabicToLatinDigits),
                            t!("item-shape-digits-latin"),
                            start_of(&latin_d),
                        );
                        add_pill(
                            ShapeGroup::Arabic,
                            MenuAction::Transform(ClipTransform::ArabicToLatinDigits),
                            t!("item-shape-digits-latin"),
                        );
                    }
                    let arabic_d = latin_to_arabic_digits(text);
                    if arabic_d != text {
                        offer(
                            ShapeGroup::Arabic,
                            MenuAction::Transform(ClipTransform::LatinToArabicDigits),
                            t!("item-shape-digits-arabic"),
                            start_of(&arabic_d),
                        );
                    }
                }

                // 4) Lines & Case
                if trimmed.contains('\n') {
                    let line_count = text.lines().count();
                    let joined = one_line(text);
                    if !joined.is_empty() {
                        offer(
                            ShapeGroup::LinesCase,
                            MenuAction::Transform(ClipTransform::OneLine),
                            t!("item-shape-one-line"),
                            start_of(&joined),
                        );
                    }
                    let deduped = deduplicate_lines(text);
                    if deduped.lines().count() < line_count {
                        offer(
                            ShapeGroup::LinesCase,
                            MenuAction::Transform(ClipTransform::DeduplicateLines),
                            t!("item-shape-dedupe-lines"),
                            t!("item-shape-lines", count = deduped.lines().count()),
                        );
                        add_pill(
                            ShapeGroup::LinesCase,
                            MenuAction::Transform(ClipTransform::DeduplicateLines),
                            t!("item-shape-dedupe-lines"),
                        );
                        let counted = extra::count_duplicates(text);
                        offer(
                            ShapeGroup::LinesCase,
                            MenuAction::Transform(ClipTransform::CountDuplicates),
                            t!("item-shape-count-dupes"),
                            start_of(&counted),
                        );
                    }
                    let sorted = sort_lines(text);
                    if sorted != text {
                        offer(
                            ShapeGroup::LinesCase,
                            MenuAction::Transform(ClipTransform::SortLines),
                            t!("item-shape-sort-lines"),
                            start_of(&sorted),
                        );
                    }
                    let reversed = extra::reverse_lines(text);
                    if reversed != text {
                        offer(
                            ShapeGroup::LinesCase,
                            MenuAction::Transform(ClipTransform::ReverseLines),
                            t!("item-shape-reverse-lines"),
                            start_of(&reversed),
                        );
                    }
                    let has_unbulleted = text
                        .lines()
                        .any(|l| !l.trim().is_empty() && !l.trim_start().starts_with("- "));
                    if has_unbulleted {
                        let bullets = bullet_list(text);
                        offer(
                            ShapeGroup::LinesCase,
                            MenuAction::Transform(ClipTransform::BulletList),
                            t!("item-shape-bullet-list"),
                            start_of(&bullets),
                        );
                    }
                    let numbered = extra::numbered_list(text);
                    if !numbered.is_empty() && numbered != trimmed {
                        offer(
                            ShapeGroup::LinesCase,
                            MenuAction::Transform(ClipTransform::NumberedList),
                            t!("item-shape-numbered-list"),
                            start_of(&numbered),
                        );
                    }
                    let comma_joined = extra::join_comma(text);
                    if comma_joined.contains(", ") {
                        offer(
                            ShapeGroup::LinesCase,
                            MenuAction::Transform(ClipTransform::JoinComma),
                            t!("item-shape-join-comma"),
                            start_of(&comma_joined),
                        );
                        let quoted = extra::quote_lines(text);
                        offer(
                            ShapeGroup::LinesCase,
                            MenuAction::Transform(ClipTransform::QuoteLines),
                            t!("item-shape-quote-lines"),
                            start_of(&quoted),
                        );
                    }
                }
                if jwt.is_none() && b64_dec.is_none() && ts.is_none() {
                    let sample: String = text.trim_start().chars().take(200).collect();
                    let titled = title_case(&sample);
                    if sample.chars().any(|c| c.is_ascii_alphabetic()) && titled != sample {
                        offer(
                            ShapeGroup::LinesCase,
                            MenuAction::Transform(ClipTransform::TitleCase),
                            t!("item-shape-title"),
                            start_of(&titled),
                        );
                    }
                    if text.chars().any(|c| !c.to_uppercase().eq([c])) {
                        offer(
                            ShapeGroup::LinesCase,
                            MenuAction::Transform(ClipTransform::UpperCase),
                            t!("item-shape-upper"),
                            start_of(&sample.to_uppercase()),
                        );
                    }
                    if text.chars().any(|c| !c.to_lowercase().eq([c])) {
                        offer(
                            ShapeGroup::LinesCase,
                            MenuAction::Transform(ClipTransform::LowerCase),
                            t!("item-shape-lower"),
                            start_of(&sample.to_lowercase()),
                        );
                    }
                    if is_short_identifier_candidate(text) {
                        let camel = to_camel_case(text);
                        if camel != trimmed {
                            offer(
                                ShapeGroup::LinesCase,
                                MenuAction::Transform(ClipTransform::CamelCase),
                                t!("item-shape-camel"),
                                start_of(&camel),
                            );
                        }
                        let snake = to_separated_case(text, '_');
                        if snake != trimmed {
                            offer(
                                ShapeGroup::LinesCase,
                                MenuAction::Transform(ClipTransform::SnakeCase),
                                t!("item-shape-snake"),
                                start_of(&snake),
                            );
                        }
                        let kebab = to_separated_case(text, '-');
                        if kebab != trimmed {
                            offer(
                                ShapeGroup::LinesCase,
                                MenuAction::Transform(ClipTransform::KebabCase),
                                t!("item-shape-kebab"),
                                start_of(&kebab),
                            );
                        }
                    }
                }

                // 5) Developer (compact footer, only when useful)
                if let Some(unescaped) = crate::json::unescape_string(text) {
                    offer(
                        ShapeGroup::Developer,
                        MenuAction::Transform(ClipTransform::UnescapeJsonString),
                        t!("item-shape-unescape-json"),
                        start_of(&unescaped),
                    );
                }
                if text.contains(['"', '\\', '\n', '\t']) {
                    offer(
                        ShapeGroup::Developer,
                        MenuAction::Transform(ClipTransform::EscapeJsonString),
                        t!("item-shape-escape-json"),
                        start_of(&crate::json::escape_string(text)),
                    );
                }
                if jwt.is_none() && b64_dec.is_none() && text.len() <= 4096 {
                    let b64 = base64::engine::general_purpose::STANDARD.encode(text);
                    offer(
                        ShapeGroup::Developer,
                        MenuAction::Transform(ClipTransform::EncodeBase64),
                        t!("item-shape-encode-base64"),
                        start_of(&b64),
                    );
                }
                if text.len() <= 4096 {
                    offer(
                        ShapeGroup::Developer,
                        MenuAction::Transform(ClipTransform::HashSha256),
                        t!("item-shape-sha256"),
                        start_of(&extra::sha256_hex(text.as_bytes())),
                    );
                }
                if !trimmed.is_empty() && !trimmed.contains('\n') && trimmed.len() <= 271 {
                    offer(
                        ShapeGroup::Developer,
                        MenuAction::ShowQrCode,
                        t!("item-show-qr"),
                        String::new(),
                    );
                }
                if !trimmed.is_empty()
                    && trimmed.chars().count() <= crate::paste::MAX_KEYSTROKE_CHARS
                {
                    offer(
                        ShapeGroup::Developer,
                        MenuAction::PasteAsKeystrokes,
                        t!("item-paste-keystrokes"),
                        String::new(),
                    );
                }
            }
        }
        Kind::Link => {
            let text: &str = &it.text;
            let trimmed = text.trim();
            let cleaned = clean_url(text);
            if cleaned != trimmed {
                offer(
                    ShapeGroup::LinkClean,
                    MenuAction::Transform(ClipTransform::CleanUrl),
                    t!("item-shape-clean-url"),
                    start_of(&cleaned),
                );
                add_pill(
                    ShapeGroup::LinkClean,
                    MenuAction::Transform(ClipTransform::CleanUrl),
                    t!("item-shape-clean-url-short"),
                );
            }
            let no_query = url_without_query(text);
            if no_query != trimmed {
                offer(
                    ShapeGroup::LinkClean,
                    MenuAction::Transform(ClipTransform::UrlWithoutQuery),
                    t!("item-shape-url-no-query"),
                    start_of(&no_query),
                );
            }
            let decoded = percent_decode(text);
            if decoded != trimmed {
                offer(
                    ShapeGroup::LinkClean,
                    MenuAction::Transform(ClipTransform::UrlDecode),
                    t!("item-shape-url-decode"),
                    start_of(&decoded),
                );
                add_pill(
                    ShapeGroup::LinkClean,
                    MenuAction::Transform(ClipTransform::UrlDecode),
                    t!("item-shape-url-decode"),
                );
            }
            if trimmed != text {
                offer(
                    ShapeGroup::LinkClean,
                    MenuAction::Transform(ClipTransform::Trim),
                    t!("item-trim-whitespace"),
                    String::new(),
                );
            }
            if has_private_browser() {
                offer(
                    ShapeGroup::LinkClean,
                    MenuAction::OpenLinkPrivate,
                    t!("item-open-link-private"),
                    String::new(),
                );
            }
            if trimmed.len() <= 271 {
                offer(
                    ShapeGroup::LinkClean,
                    MenuAction::ShowQrCode,
                    t!("item-show-qr"),
                    String::new(),
                );
            }
            add_pill(
                ShapeGroup::LinkClean,
                MenuAction::OpenLink,
                t!("details-open-in-browser"),
            );

            let dom = url_domain(text);
            if !dom.is_empty() && dom != trimmed {
                offer(
                    ShapeGroup::LinkCopyAs,
                    MenuAction::Transform(ClipTransform::UrlDomain),
                    t!("item-shape-url-domain"),
                    start_of(&dom),
                );
            }
            if let Some(path) = extra::url_path(text) {
                offer(
                    ShapeGroup::LinkCopyAs,
                    MenuAction::Transform(ClipTransform::UrlPath),
                    t!("item-shape-url-path"),
                    start_of(&path),
                );
            }
            offer(
                ShapeGroup::LinkCopyAs,
                MenuAction::Transform(ClipTransform::UrlToMarkdown),
                t!("item-shape-url-markdown"),
                start_of(&url_to_markdown(text)),
            );
            offer(
                ShapeGroup::LinkCopyAs,
                MenuAction::Transform(ClipTransform::UrlToHtml),
                t!("item-shape-url-html"),
                start_of(&url_to_html(text)),
            );
            offer(
                ShapeGroup::LinkCopyAs,
                MenuAction::Transform(ClipTransform::UrlToCurl),
                t!("item-shape-url-curl"),
                "curl -i".into(),
            );
            offer(
                ShapeGroup::LinkCopyAs,
                MenuAction::Transform(ClipTransform::UrlDefang),
                t!("item-shape-url-defang"),
                start_of(&extra::url_defang(text)),
            );
            if let Some(qjson) = url_query_to_json(text) {
                offer(
                    ShapeGroup::LinkCopyAs,
                    MenuAction::Transform(ClipTransform::UrlQueryToJson),
                    t!("item-shape-url-query-json"),
                    t!("item-shape-lines", count = qjson.lines().count()),
                );
            }
            if trimmed.chars().count() <= crate::paste::MAX_KEYSTROKE_CHARS {
                offer(
                    ShapeGroup::LinkCopyAs,
                    MenuAction::PasteAsKeystrokes,
                    t!("item-paste-keystrokes"),
                    String::new(),
                );
            }
        }
        Kind::Image => {
            if super::image_text(it).is_some() {
                add_pill(
                    ShapeGroup::ImageCopy,
                    MenuAction::CopyImageText,
                    t!("item-copy-image-text"),
                );
            }
            add_pill(
                ShapeGroup::ImageCopy,
                MenuAction::Image(ImageAction::CopyAsFile),
                t!("item-image-copy-file"),
            );
            add_pill(
                ShapeGroup::ImageCopy,
                MenuAction::Image(ImageAction::CopyBase64DataUrl),
                t!("item-image-copy-base64-short"),
            );
            offer(
                ShapeGroup::ImageCopy,
                MenuAction::Image(ImageAction::CopyAsFile),
                t!("item-image-copy-file"),
                ".png".into(),
            );
            offer(
                ShapeGroup::ImageCopy,
                MenuAction::Image(ImageAction::CopyBase64DataUrl),
                t!("item-image-copy-base64"),
                "data:image/png".into(),
            );
            offer(
                ShapeGroup::ImageCopy,
                MenuAction::Image(ImageAction::CopyMarkdownDataUrl),
                t!("item-image-copy-markdown"),
                "![](data:…)".into(),
            );
            offer(
                ShapeGroup::ImageExport,
                MenuAction::Image(ImageAction::CopyCompressedJpeg),
                t!("item-image-copy-jpeg"),
                ".jpg".into(),
            );
            offer(
                ShapeGroup::ImageExport,
                MenuAction::Image(ImageAction::CopyCompressedWebp),
                t!("item-image-copy-webp"),
                ".webp".into(),
            );
            offer(
                ShapeGroup::ImageExport,
                MenuAction::Image(ImageAction::CopyResized),
                t!("item-image-copy-resized"),
                "≤1280px".into(),
            );
            offer(
                ShapeGroup::ImageExport,
                MenuAction::Image(ImageAction::CopyRotated90),
                t!("item-image-rotate-90"),
                "90°".into(),
            );
            offer(
                ShapeGroup::ImageExport,
                MenuAction::Image(ImageAction::CopyTrimmedBorders),
                t!("item-image-trim-borders"),
                String::new(),
            );
            offer(
                ShapeGroup::ImageExport,
                MenuAction::Image(ImageAction::CopyStrippedPng),
                t!("item-image-strip-exif"),
                ".png".into(),
            );
            offer(
                ShapeGroup::ImageExport,
                MenuAction::Image(ImageAction::ReadTextAgain),
                t!("item-image-read-again"),
                String::new(),
            );
        }
        Kind::Files => {
            let paths: Vec<&str> = it
                .text
                .lines()
                .map(|l| l.trim().trim_matches('"'))
                .filter(|l| !l.is_empty())
                .collect();
            let paths_count = paths.len().max(1);
            let first = paths.first().map(Path::new);
            let is_single_dir = paths_count == 1 && first.is_some_and(looks_like_dir_path);
            let is_single_text = paths_count == 1
                && first.is_some_and(|p| !looks_like_dir_path(p) && has_text_file_ext(p));
            let path_label = if paths_count > 1 {
                t!("item-file-copy-paths")
            } else {
                t!("item-file-copy-path")
            };
            let reveal_label = if is_single_dir {
                t!("item-path-open-explorer")
            } else {
                t!("item-path-reveal-explorer")
            };
            add_pill(
                ShapeGroup::FilePaths,
                MenuAction::Transform(ClipTransform::FileFullPaths),
                path_label.clone(),
            );
            if is_single_text {
                add_pill(
                    ShapeGroup::FileActions,
                    MenuAction::File(FileAction::CopyContents),
                    t!("item-file-copy-contents"),
                );
            } else if is_single_dir {
                add_pill(
                    ShapeGroup::FileActions,
                    MenuAction::File(FileAction::OpenInTerminal),
                    t!("item-file-open-terminal"),
                );
            } else if first.is_some() {
                add_pill(
                    ShapeGroup::FileActions,
                    MenuAction::File(FileAction::RevealInExplorer),
                    reveal_label.clone(),
                );
            }

            offer(
                ShapeGroup::FilePaths,
                MenuAction::Transform(ClipTransform::FileFullPaths),
                path_label,
                start_of(&it.text),
            );
            offer(
                ShapeGroup::FilePaths,
                MenuAction::Transform(ClipTransform::FileQuotedPaths),
                t!("item-file-copy-quoted"),
                start_of(&file_quoted_paths(&it.text)),
            );
            if it.text.contains('\\') {
                offer(
                    ShapeGroup::FilePaths,
                    MenuAction::Transform(ClipTransform::FileForwardSlashes),
                    t!("item-file-copy-slashes"),
                    "/".into(),
                );
            }
            if let Some(wsl) = extra::file_wsl_path(&it.text) {
                offer(
                    ShapeGroup::FilePaths,
                    MenuAction::Transform(ClipTransform::FileWslPath),
                    t!("item-file-copy-wsl"),
                    start_of(&wsl),
                );
            }
            offer(
                ShapeGroup::FilePaths,
                MenuAction::Transform(ClipTransform::FileNamesOnly),
                t!("item-file-copy-names", count = paths_count),
                start_of(&file_names_only(&it.text)),
            );
            if first.is_some() {
                offer(
                    ShapeGroup::FileActions,
                    MenuAction::File(FileAction::RevealInExplorer),
                    reveal_label,
                    String::new(),
                );
                if !is_single_dir {
                    offer(
                        ShapeGroup::FileActions,
                        MenuAction::File(FileAction::OpenFile),
                        t!("item-file-open"),
                        String::new(),
                    );
                }
                if let Some((editor_name, _)) = extra::detected_editor() {
                    offer(
                        ShapeGroup::FileActions,
                        MenuAction::File(FileAction::OpenInEditor),
                        t!("item-file-open-editor", editor = *editor_name),
                        String::new(),
                    );
                }
                offer(
                    ShapeGroup::FileActions,
                    MenuAction::File(FileAction::OpenInTerminal),
                    t!("item-file-open-terminal"),
                    String::new(),
                );
                if is_single_text {
                    offer(
                        ShapeGroup::FileActions,
                        MenuAction::File(FileAction::CopyContents),
                        t!("item-file-copy-contents"),
                        String::new(),
                    );
                }
                if paths_count == 1 && !is_single_dir {
                    offer(
                        ShapeGroup::FileActions,
                        MenuAction::File(FileAction::CopyFileHash),
                        t!("item-file-copy-hash"),
                        "SHA-256".into(),
                    );
                }
                if paths_count == 1 {
                    offer(
                        ShapeGroup::FileActions,
                        MenuAction::File(FileAction::CopyFileMeta),
                        t!("item-file-copy-meta"),
                        String::new(),
                    );
                }
            }
        }
    }

    (shapes, pills)
}

impl App {
    /// Cached grouped menu items and max-2 Quick Pills for `it`, returned as
    /// a cheap `Arc::clone` so 60 FPS rendering does zero repeated parsing,
    /// string allocations or disk `stat` checks.
    pub(super) fn item_actions(&mut self, it: &Item) -> Arc<ItemActions> {
        let has_ocr = super::image_text(it).is_some();
        let marks = self.cfg.markdown_marks;
        if let Some(cached) = self.shapes.as_ref() {
            if cached.item_id == it.id
                && Arc::ptr_eq(&cached.text, &it.text)
                && cached.has_ocr == has_ocr
                && cached.marks == marks
            {
                return Arc::clone(cached);
            }
        }
        let (shapes, quick_pills) = build_actions(it, &marks);
        let built = Arc::new(ItemActions {
            item_id: it.id,
            text: it.text.clone(),
            has_ocr,
            marks,
            shapes,
            quick_pills,
        });
        self.shapes = Some(Arc::clone(&built));
        built
    }

    /// Copies or pastes the text of an item after applying one transform.
    pub(super) fn copy_transformed(&mut self, id: u64, paste: Paste, transform: ClipTransform) {
        self.copy_transformed_chain(id, paste, &[transform]);
    }

    /// Copies or pastes the text of an item after applying one or more
    /// transforms in canonical order. Records `last_transform` so `Ctrl+Shift+R`
    /// can repeat it on any future item.
    pub(super) fn copy_transformed_chain(
        &mut self,
        id: u64,
        paste: Paste,
        transforms: &[ClipTransform],
    ) {
        let Some(mut item) = self.library.get(id).cloned() else {
            return;
        };
        let Some(transformed) = apply_chain(&item.text, transforms, &self.cfg.markdown_marks)
        else {
            self.toast(t!("toast-transform-empty"));
            return;
        };
        self.last_transform = Some(transforms.to_vec());
        item.kind = Kind::Text;
        item.text = transformed.into();
        item.formatted = false;
        let flags = self.flags.clone();
        let store = self.library.store().clone();
        self.background.run(move || {
            let result =
                write_clipboard(&flags, || clipboard::copy_item(&item, &store.images, None));
            Done::Copied { id, paste, result }
        });
    }

    /// Re-applies `last_transform` (from `Ctrl+Shift+R`) to item `id`.
    pub(super) fn repeat_last_transform(&mut self, id: u64) {
        let Some(chain) = self.last_transform.clone() else {
            return;
        };
        let Some(it) = self.library.get(id) else {
            return;
        };
        if !matches!(it.kind, Kind::Text | Kind::Link) {
            return;
        }
        let paste = if paste::exists(self.win.previous.load(Ordering::SeqCst)) {
            Paste::Yes
        } else {
            Paste::No
        };
        self.copy_transformed_chain(id, paste, &chain);
    }

    /// Appends item `id`'s text to the newest text/link item in history (joined
    /// by a newline) and puts the combined text on the clipboard (or pastes).
    pub(super) fn append_to_newest(&mut self, id: u64) {
        let Some(it) = self.library.get(id).cloned() else {
            return;
        };
        let Some(newest) = self
            .library
            .items()
            .iter()
            .rev()
            .find(|cand| cand.id != id && matches!(cand.kind, Kind::Text | Kind::Link))
            .cloned()
        else {
            return;
        };
        let combined = format!("{}\n{}", newest.text, it.text);
        let paste = if paste::exists(self.win.previous.load(Ordering::SeqCst)) {
            Paste::Yes
        } else {
            Paste::No
        };
        let mut item = it;
        item.kind = Kind::Text;
        item.text = combined.into();
        item.formatted = false;
        let flags = self.flags.clone();
        let store = self.library.store().clone();
        self.background.run(move || {
            let result =
                write_clipboard(&flags, || clipboard::copy_item(&item, &store.images, None));
            Done::Copied { id, paste, result }
        });
    }

    /// Types an item's text directly as Unicode keystrokes into the previous
    /// foreground window (useful where Ctrl+V is disabled).
    pub(super) fn paste_as_keystrokes(&mut self, id: u64) {
        let Some(it) = self.library.get(id).cloned() else {
            return;
        };
        let window = self.win.previous.load(Ordering::SeqCst);
        if !paste::exists(window) {
            self.set_error(t!("error-no-target-window"));
            return;
        }
        if paste::is_out_of_reach(window) {
            self.toast(t!("toast-type-admin"));
            return;
        }
        let text = it.text.to_string();
        self.win.hide();
        self.background
            .run(move || match paste::type_into(window, &text) {
                Ok(()) => Done::Typed,
                Err(e) => {
                    log::warn!("typing keystrokes failed: {e:#}");
                    Done::TypeFailed
                }
            });
    }

    /// Runs an image export / transform action on the background thread.
    /// Prepares/encodes all pixels BEFORE entering `write_clipboard` so
    /// `ignore_next` is held only for the final clipboard write.
    pub(super) fn run_image_action(&mut self, id: u64, paste: Paste, action: ImageAction) {
        if action == ImageAction::ReadTextAgain {
            self.run(Command::ReadAgain(id));
            return;
        }
        let Some(it) = self.library.get(id).cloned() else {
            return;
        };
        let Some(stored) = it.image.clone() else {
            return;
        };
        let flags = self.flags.clone();
        let images = self.library.store().images.clone();
        self.background.run(move || {
            enum Prepared {
                Files(Vec<PathBuf>),
                Text(String),
                Image(image::RgbaImage),
            }
            let prepared = (|| -> anyhow::Result<Prepared> {
                let img = images.open(id, &stored)?;
                match action {
                    ImageAction::CopyAsFile => {
                        let out = photos::free_export_path(id, "png")?;
                        img.save(&out)?;
                        Ok(Prepared::Files(vec![out]))
                    }
                    ImageAction::CopyBase64DataUrl => {
                        let mut buf = std::io::Cursor::new(Vec::new());
                        img.write_to(&mut buf, image::ImageFormat::Png)?;
                        let encoded =
                            base64::engine::general_purpose::STANDARD.encode(buf.into_inner());
                        Ok(Prepared::Text(format!("data:image/png;base64,{encoded}")))
                    }
                    ImageAction::CopyMarkdownDataUrl => {
                        let mut buf = std::io::Cursor::new(Vec::new());
                        img.write_to(&mut buf, image::ImageFormat::Png)?;
                        let encoded =
                            base64::engine::general_purpose::STANDARD.encode(buf.into_inner());
                        Ok(Prepared::Text(format!(
                            "![](data:image/png;base64,{encoded})"
                        )))
                    }
                    ImageAction::CopyCompressedJpeg => {
                        let out = photos::free_export_path(id, "jpg")?;
                        let rgb = flatten_rgba_to_rgb(&img);
                        let mut file = std::fs::File::create(&out)?;
                        let mut enc =
                            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, 82);
                        enc.encode_image(&rgb)?;
                        Ok(Prepared::Files(vec![out]))
                    }
                    ImageAction::CopyCompressedWebp => {
                        let out = photos::free_export_path(id, "webp")?;
                        let mut file = std::fs::File::create(&out)?;
                        img.write_to(&mut file, image::ImageFormat::WebP)?;
                        Ok(Prepared::Files(vec![out]))
                    }
                    ImageAction::CopyResized => {
                        let (w, h) = (img.width(), img.height());
                        let target_w = (w / 2).clamp(1, 1280);
                        let target_h =
                            ((h as u64 * target_w as u64) / w.max(1) as u64).max(1) as u32;
                        let resized = img
                            .resize(target_w, target_h, image::imageops::FilterType::Lanczos3)
                            .into_rgba8();
                        Ok(Prepared::Image(resized))
                    }
                    ImageAction::CopyRotated90 => Ok(Prepared::Image(img.rotate90().into_rgba8())),
                    ImageAction::CopyTrimmedBorders => {
                        let cropped =
                            extra::trim_image_borders(&img).unwrap_or_else(|| img.to_rgba8());
                        Ok(Prepared::Image(cropped))
                    }
                    ImageAction::CopyStrippedPng => {
                        // Re-encoding RGBA pixels drops EXIF, ICC, tEXt, iTXt metadata chunks.
                        let out = photos::free_export_path(id, "png")?;
                        img.to_rgba8().save(&out)?;
                        Ok(Prepared::Files(vec![out]))
                    }
                    ImageAction::ReadTextAgain => unreachable!(),
                }
            })();
            let result = match prepared {
                Ok(Prepared::Files(files)) => {
                    write_clipboard(&flags, || clipboard::copy_files(&files))
                }
                Ok(Prepared::Text(text)) => write_clipboard(&flags, || clipboard::copy_text(&text)),
                Ok(Prepared::Image(rgba)) => {
                    write_clipboard(&flags, || clipboard::copy_image(&rgba))
                }
                Err(e) => Err(CopyError::Other(format!("{e:#}"))),
            };
            let effective_paste = match action {
                ImageAction::CopyBase64DataUrl
                | ImageAction::CopyMarkdownDataUrl
                | ImageAction::CopyResized
                | ImageAction::CopyRotated90
                | ImageAction::CopyTrimmedBorders => paste,
                _ => Paste::No,
            };
            Done::Copied {
                id,
                paste: effective_paste,
                result,
            }
        });
    }

    /// Runs a file / copied-path action safely (using `ShellExecuteExW` on
    /// Windows and `.current_dir(dir)` for Terminal).
    pub(super) fn run_file_action(&mut self, id: u64, paste: Paste, action: FileAction) {
        let Some(it) = self.library.get(id).cloned() else {
            return;
        };
        let Some(path) = item_primary_path(&it) else {
            return;
        };
        match action {
            FileAction::RevealInExplorer => {
                self.show_in_folder(&path);
            }
            FileAction::OpenFile => {
                if let Err(e) = open_path_default(&path) {
                    self.set_error(log_error!("error-opening-folder", error = e.to_string()));
                }
            }
            FileAction::OpenInEditor => {
                if let Err(e) = extra::open_in_editor(&path) {
                    self.set_error(log_error!("error-opening-folder", error = e.to_string()));
                }
            }
            FileAction::OpenInTerminal => {
                let dir = if path.is_dir() {
                    path
                } else {
                    match path.parent().filter(|p| p.is_dir()) {
                        Some(parent) => parent.to_path_buf(),
                        None => {
                            self.set_error(log_error!(
                                "error-opening-folder",
                                error = path.display().to_string()
                            ));
                            return;
                        }
                    }
                };
                if let Err(e) = open_in_terminal(&dir) {
                    self.set_error(log_error!("error-opening-folder", error = e.to_string()));
                }
            }
            FileAction::CopyContents => {
                let flags = self.flags.clone();
                self.background.run(move || {
                    let result = match read_text_file_contents(&path) {
                        Ok(text) => write_clipboard(&flags, || clipboard::copy_text(&text)),
                        Err(e) => Err(CopyError::Other(format!("{e:#}"))),
                    };
                    Done::Copied { id, paste, result }
                });
            }
            FileAction::CopyFileHash => {
                let flags = self.flags.clone();
                self.background.run(move || {
                    let result = match extra::file_sha256_hex(&path) {
                        Ok(text) => write_clipboard(&flags, || clipboard::copy_text(&text)),
                        Err(e) => Err(CopyError::Other(format!("{e:#}"))),
                    };
                    Done::Copied { id, paste, result }
                });
            }
            FileAction::CopyFileMeta => {
                let flags = self.flags.clone();
                self.background.run(move || {
                    let result = match extra::file_metadata_summary(&path) {
                        Ok(text) => write_clipboard(&flags, || clipboard::copy_text(&text)),
                        Err(e) => Err(CopyError::Other(format!("{e:#}"))),
                    };
                    Done::Copied { id, paste, result }
                });
            }
        }
    }

    /// Opens a URL in a private/incognito browser window; never silently
    /// falls back to a normal non-private window.
    pub(super) fn open_link_private(&mut self, url: &str) {
        let trimmed = url.trim();
        if !try_open_private_browser(trimmed) {
            self.set_error(log_error!("error-private-browser"));
        }
    }
}

/// Opens `path` with the OS default handler. On Windows uses `ShellExecuteExW`
/// directly (never `cmd /C start`, so `&`, `%`, and spaces are completely safe).
fn open_path_default(path: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        photos::shell_open(path.as_os_str(), false)
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(path).spawn()?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(path).spawn()?;
        Ok(())
    }
}

/// Opens a terminal in `dir`. Uses `.current_dir(dir)` with `-d .` for
/// Windows Terminal so `;` in folder names can never split `wt` commands.
fn open_in_terminal(dir: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        if std::process::Command::new("wt")
            .args(["-d", "."])
            .current_dir(dir)
            .spawn()
            .is_ok()
        {
            return Ok(());
        }
        std::process::Command::new("powershell")
            .arg("-NoExit")
            .current_dir(dir)
            .spawn()?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .args(["-a", "Terminal"])
            .arg(dir)
            .spawn()?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("x-terminal-emulator")
            .current_dir(dir)
            .spawn()?;
        Ok(())
    }
}

/// Resolves the best private-browsing browser command `(exe, flag)` once per
/// run: checks the user's default HTTPS browser first on Windows, then
/// falls back to installed browsers supporting private mode.
fn private_browser_cmd() -> Option<(PathBuf, &'static str)> {
    static CACHED: OnceLock<Option<(PathBuf, &'static str)>> = OnceLock::new();
    CACHED.get_or_init(detect_private_browser).clone()
}

fn has_private_browser() -> bool {
    private_browser_cmd().is_some()
}

fn try_open_private_browser(url: &str) -> bool {
    let Some((exe, flag)) = private_browser_cmd() else {
        return false;
    };
    std::process::Command::new(exe)
        .args([flag, url])
        .spawn()
        .is_ok()
}

#[cfg(windows)]
fn detect_private_browser() -> Option<(PathBuf, &'static str)> {
    // Prefer the user's default HTTPS browser from Windows UserChoice.
    if let Ok(key) = windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice")
    {
        if let Ok(prog_id) = key.get_string("ProgId") {
            let lower = prog_id.to_ascii_lowercase();
            let preferred: &[(&str, &str)] = if lower.contains("chrome") {
                &[
                    (
                        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
                        "--incognito",
                    ),
                    (
                        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
                        "--incognito",
                    ),
                ]
            } else if lower.contains("firefox") {
                &[(
                    r"C:\Program Files\Mozilla Firefox\firefox.exe",
                    "-private-window",
                )]
            } else if lower.contains("brave") {
                &[
                    (
                        r"C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe",
                        "--incognito",
                    ),
                    (
                        r"C:\Program Files (x86)\BraveSoftware\Brave-Browser\Application\brave.exe",
                        "--incognito",
                    ),
                ]
            } else if lower.contains("edge") {
                &[
                    (
                        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
                        "--inprivate",
                    ),
                    (
                        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
                        "--inprivate",
                    ),
                ]
            } else {
                &[]
            };
            for (exe, flag) in preferred {
                let p = PathBuf::from(exe);
                if p.exists() {
                    return Some((p, *flag));
                }
            }
        }
    }
    let fallbacks: &[(&str, &str)] = &[
        (
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            "--incognito",
        ),
        (
            r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
            "--incognito",
        ),
        (
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            "--inprivate",
        ),
        (
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
            "--inprivate",
        ),
        (
            r"C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe",
            "--incognito",
        ),
        (
            r"C:\Program Files\Mozilla Firefox\firefox.exe",
            "-private-window",
        ),
    ];
    for (exe, flag) in fallbacks {
        let p = PathBuf::from(exe);
        if p.exists() {
            return Some((p, *flag));
        }
    }
    None
}

#[cfg(not(windows))]
fn detect_private_browser() -> Option<(PathBuf, &'static str)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Item, Origin};

    fn text_item(text: &str) -> Item {
        Item {
            id: 1,
            kind: Kind::Text,
            text: text.into(),
            image: None,
            width: 0,
            height: 0,
            uses: 0,
            ocr: None,
            app: None,
            program: None,
            source: None,
            created: 0,
            pinned: false,
            formatted: false,
            origin: Origin::Clipboard,
            tags: Vec::new(),
            name: None,
            hash: 0,
        }
    }

    fn link_item(url: &str) -> Item {
        let mut it = text_item(url);
        it.kind = Kind::Link;
        it
    }

    #[test]
    fn json_only_offers_code_and_json_actions_never_prose_case() {
        let it = text_item(r#"{"user":"nour","active":true}"#);
        let (shapes, pills) = build_actions(&it, &crate::markdown::Marks::default());
        let transforms: Vec<ClipTransform> = shapes
            .iter()
            .filter_map(|s| match s.action {
                MenuAction::Transform(t) => Some(t),
                _ => None,
            })
            .collect();
        assert!(transforms.contains(&ClipTransform::TidyJson));
        assert!(transforms.contains(&ClipTransform::JsonToYaml));
        assert!(transforms.contains(&ClipTransform::MarkdownCodeBlock));
        assert!(transforms.contains(&ClipTransform::EscapeJsonString));
        assert!(!transforms.contains(&ClipTransform::UpperCase));
        assert!(!transforms.contains(&ClipTransform::LowerCase));
        assert!(!transforms.contains(&ClipTransform::NormalizeArabic));
        assert_eq!(pills.len(), 2);
    }

    #[test]
    fn windows_crlf_does_not_trigger_false_line_transforms_and_stays_crlf() {
        let it = text_item("Alpha\r\nBeta\r\n");
        let (shapes, _) = build_actions(&it, &crate::markdown::Marks::default());
        let transforms: Vec<ClipTransform> = shapes
            .iter()
            .filter_map(|s| match s.action {
                MenuAction::Transform(t) => Some(t),
                _ => None,
            })
            .collect();
        assert!(
            !transforms.contains(&ClipTransform::DeduplicateLines),
            "no duplicates in Alpha\\r\\nBeta"
        );
        assert!(
            !transforms.contains(&ClipTransform::RemoveEmptyLines),
            "no empty lines in Alpha\\r\\nBeta"
        );
        assert!(
            !transforms.contains(&ClipTransform::SortLines),
            "already sorted"
        );
        // Preserves \r\n when a transform actually runs.
        assert_eq!(bullet_list("Alpha\r\nBeta\r\n"), "- Alpha\r\n- Beta\r\n");
    }

    #[test]
    fn arabic_options_only_appear_for_arabic_text() {
        let en = text_item("Hello World");
        let (en_shapes, _) = build_actions(&en, &crate::markdown::Marks::default());
        assert!(!en_shapes.iter().any(|s| s.group == ShapeGroup::Arabic));

        let ar = text_item("إجتماع الساعة ٥ النهائى");
        let (ar_shapes, _) = build_actions(&ar, &crate::markdown::Marks::default());
        assert!(ar_shapes.iter().any(|s| s.group == ShapeGroup::Arabic));
        assert_eq!(normalize_arabic("إجتماع النهائى"), "اجتماع النهائي");
        assert_eq!(arabic_to_latin_digits("الساعة ٥:٣٠"), "الساعة 5:30");
        assert_eq!(latin_to_arabic_digits("الساعة 5:30"), "الساعة ٥:٣٠");
    }

    #[test]
    fn combine_chain_runs_in_canonical_order_and_returns_none_when_empty() {
        let input = "  إجتماع ٥  \n\n  تحديث ٥  \n  إجتماع ٥  ";
        let result = apply_chain(
            input,
            &[
                ClipTransform::BulletList,
                ClipTransform::SortLines,
                ClipTransform::DeduplicateLines,
                ClipTransform::ArabicToLatinDigits,
                ClipTransform::NormalizeArabic,
                ClipTransform::RemoveEmptyLines,
                ClipTransform::Trim,
                ClipTransform::CollapseSpaces,
            ],
            &crate::markdown::Marks::default(),
        );
        assert_eq!(result.as_deref(), Some("- اجتماع 5\n- تحديث 5"));

        // Empty result returns None instead of silently copying original.
        assert_eq!(
            apply_chain(
                "   ",
                &[ClipTransform::Trim],
                &crate::markdown::Marks::default()
            ),
            None
        );

        // Extract/Decode run before UpperCase so links & Base64 aren't broken.
        assert_eq!(
            apply_chain(
                "Check https://example.com/a now",
                &[ClipTransform::UpperCase, ClipTransform::ExtractUrls],
                &crate::markdown::Marks::default()
            )
            .as_deref(),
            Some("HTTPS://EXAMPLE.COM/A")
        );

        // Mutually exclusive groups catch conflicts.
        assert_eq!(
            ClipTransform::UpperCase.conflict_group(),
            ClipTransform::LowerCase.conflict_group()
        );
        assert_eq!(
            ClipTransform::TidyJson.conflict_group(),
            ClipTransform::MinifyJson.conflict_group()
        );
        assert_eq!(
            ClipTransform::OneLine.conflict_group(),
            ClipTransform::BulletList.conflict_group()
        );
    }

    #[test]
    fn clean_url_respects_site_specific_params_and_query_json_keeps_duplicates() {
        // Generic GitHub/app URL keeps `ref` and `feature` untouched!
        let gh = "https://github.com/org/repo?ref=main&feature=a";
        assert_eq!(clean_url(gh), gh);

        // YouTube strips `si` and `feature`, any site strips `utm_*` and `fbclid`.
        let yt = "https://youtu.be/abc?si=12345&feature=share&t=30";
        assert_eq!(clean_url(yt), "https://youtu.be/abc?t=30");
        let url = "https://zeenile.com/post?id=42&utm_source=twitter&fbclid=abc#top";
        assert_eq!(clean_url(url), "https://zeenile.com/post?id=42#top");

        // Strict hex in percent_decode: `%+5` stays intact.
        assert_eq!(percent_decode("https://a.test/%+5"), "https://a.test/%+5");
        assert_eq!(
            percent_decode("https://example.com/%D9%85%D8%B1%D8%AD%D8%A8%D8%A7"),
            "https://example.com/مرحبا"
        );

        // Repeated query params become JSON arrays.
        let q = url_query_to_json("https://api.test/v1?tag=a&tag=b&q=hi").unwrap();
        assert!(q.contains("\"a\"") && q.contains("\"b\""));

        // HTML link escapes `&` and `"`.
        assert_eq!(
            url_to_html("https://a.test/?x=1&y=2"),
            "<a href=\"https://a.test/?x=1&amp;y=2\">a.test</a>"
        );

        let it = link_item(url);
        let (_, pills) = build_actions(&it, &crate::markdown::Marks::default());
        assert_eq!(
            pills[0].action,
            MenuAction::Transform(ClipTransform::CleanUrl)
        );
    }

    #[test]
    fn strip_html_extract_urls_and_copied_paths_handle_edge_cases() {
        // Strip HTML separates block tags and never double-decodes entities.
        assert_eq!(strip_html("<p>one</p><p>two</p>"), "one\ntwo");
        assert_eq!(
            strip_html("<span>&amp;lt;tag&amp;gt;</span>"),
            "&lt;tag&gt;"
        );

        // Extract URLs keeps balanced parens and strips Arabic comma.
        let urls =
            extract_urls("شوف https://en.wikipedia.org/wiki/Rust_(film)، وكمان (https://a.test)");
        assert_eq!(
            urls,
            vec![
                "https://en.wikipedia.org/wiki/Rust_(film)",
                "https://a.test"
            ]
        );

        // Copied Windows folder path gets Open in Explorer & Open in Terminal,
        // and does NOT get offered UnescapeJsonString (`C:\new\table`).
        let folder = text_item(r"C:\R&D\new\table");
        let (shapes, pills) = build_actions(&folder, &crate::markdown::Marks::default());
        assert_eq!(
            pills[0].action,
            MenuAction::File(FileAction::RevealInExplorer)
        );
        assert_eq!(
            pills[1].action,
            MenuAction::File(FileAction::OpenInTerminal)
        );
        assert!(!shapes
            .iter()
            .any(|s| s.action == MenuAction::Transform(ClipTransform::UnescapeJsonString)));

        // Copied file path gets Reveal in Explorer.
        let file = text_item(r"D:\clipboard-manager\Cargo.toml");
        let (_, file_pills) = build_actions(&file, &crate::markdown::Marks::default());
        assert_eq!(
            file_pills[0].action,
            MenuAction::File(FileAction::RevealInExplorer)
        );
        assert_eq!(
            file_pills[1].action,
            MenuAction::File(FileAction::CopyContents)
        );
    }

    #[test]
    fn smart_detectors_decode_jwt_base64_timestamp_and_hsl() {
        let jwt = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6Ik5vdXIifQ.sig";
        let decoded_jwt = decode_jwt(jwt).expect("jwt payload");
        assert!(decoded_jwt.contains("\"name\": \"Nour\""));

        assert_eq!(
            decode_base64("SGVsbG8gV29ybGQ=").as_deref(),
            Some("Hello World")
        );
        assert_eq!(decode_base64("HelloWorld"), None);

        assert_eq!(
            unix_timestamp_to_date("1700000000").as_deref(),
            Some("2023-11-14 22:13:20 UTC")
        );
        assert_eq!(
            color_to_hsl("#3B82F6").as_deref(),
            Some("hsl(217, 91%, 60%)")
        );
    }

    #[test]
    fn identifier_cases_only_for_short_phrases() {
        assert_eq!(to_camel_case("hello_world_test"), "helloWorldTest");
        assert_eq!(to_separated_case("helloWorldTest", '_'), "hello_world_test");
        assert_eq!(to_separated_case("helloWorldTest", '-'), "hello-world-test");
        assert!(is_short_identifier_candidate("hello_world_test"));
        assert!(!is_short_identifier_candidate(
            "https://example.com/hello_world"
        ));
    }

    #[test]
    fn strip_html_separates_table_cells_drops_style_and_decodes_entities() {
        assert_eq!(
            strip_html("<table><tr><td>Name</td><td>Age</td></tr><tr><td>Nour</td><td>30</td></tr></table>"),
            "Name\tAge\nNour\t30"
        );
        // Empty interior cells and multi-line table markup stay aligned.
        assert_eq!(
            strip_html("<table>\n<tr>\n<td>A</td>\n<td></td>\n<td>C</td>\n</tr>\n</table>"),
            "A\t\tC"
        );
        assert_eq!(
            strip_html("<style>body { color: red; }</style><p>Hello&#8217;s &mdash; world</p>"),
            "Hello’s — world"
        );
        // Single-pass entity decoding never double-decodes `&amp;#8217;`.
        assert_eq!(strip_html("<p>&amp;#8217;</p>"), "&#8217;");
    }

    #[test]
    fn extract_urls_handles_many_trailing_parens_in_linear_time() {
        let hostile = format!("https://example.com/path{}", ")".repeat(20_000));
        let start = std::time::Instant::now();
        let urls = extract_urls(&hostile);
        assert_eq!(urls, vec!["https://example.com/path"]);
        assert!(
            start.elapsed() < std::time::Duration::from_secs(1),
            "extract_urls took {:?}",
            start.elapsed()
        );
    }

    #[test]
    fn query_to_json_keeps_order_and_edge_spaces() {
        let q = url_query_to_json("https://example.com/?z=%20hi%20&a=1&a=2").expect("json");
        let z_pos = q.find("\"z\"").expect("z");
        let a_pos = q.find("\"a\"").expect("a");
        assert!(z_pos < a_pos, "should preserve parameter order: {q}");
        assert!(q.contains("\" hi \""), "should preserve edge spaces: {q}");
        assert!(q.contains("\"1\"") && q.contains("\"2\""));
    }

    #[test]
    fn unsafe_file_paths_do_not_get_one_click_open_file_pill() {
        for sample in [
            r"\\srv\share\tool.exe",
            r"C:\Users\hp\Desktop\run.lnk",
            r"C:\Temp\tweak.reg",
            r"C:\Temp\app.jar",
        ] {
            let it = text_item(sample);
            let (_, pills) = build_actions(&it, &crate::markdown::Marks::default());
            assert_eq!(pills.len(), 1, "unexpected OpenFile pill for {sample}");
            assert_eq!(
                pills[0].action,
                MenuAction::File(FileAction::RevealInExplorer)
            );
        }
        // Safe passive document types (e.g. PDF) still get the Open file pill.
        let pdf = text_item(r"C:\Docs\report.pdf");
        let (_, pdf_pills) = build_actions(&pdf, &crate::markdown::Marks::default());
        assert_eq!(pdf_pills.len(), 2);
        assert_eq!(pdf_pills[1].action, MenuAction::File(FileAction::OpenFile));
    }

    #[test]
    fn extract_urls_and_emails_share_conflict_group() {
        assert_eq!(
            ClipTransform::ExtractUrls.conflict_group(),
            ClipTransform::ExtractEmails.conflict_group()
        );
        assert!(ClipTransform::ExtractUrls.conflict_group().is_some());
    }

    #[test]
    fn extra_power_transforms_work_accurately() {
        assert_eq!(extra::numbered_list("a\nb\nc"), "1. a\n2. b\n3. c");
        assert_eq!(extra::numbered_list("1. a\n2. b"), "1. a\n2. b");
        assert_eq!(extra::join_comma("a\nb\nc"), "a, b, c");
        assert_eq!(extra::quote_lines("id1\nid2"), "\"id1\", \"id2\"");
        assert_eq!(extra::reverse_lines("first\nsecond"), "second\nfirst");
        assert_eq!(
            extra::count_duplicates("apple\nbanana\napple\napple"),
            "3× apple\n1× banana"
        );
        assert_eq!(
            extra::sha256_hex(b"hello"),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
        let v7 =
            extra::inspect_uuid_or_ulid("018f6b4b-7d90-7c10-9a12-3456789abcde").expect("uuid v7");
        assert!(v7.starts_with("UUID v7 (RFC 4122) · 2024-"));
        let ulid = extra::inspect_uuid_or_ulid("01ARZ3NDEKTSV4RRFFQ69G5FAV").expect("ulid");
        assert!(ulid.starts_with("ULID · 2016-"));
        assert_eq!(
            extra::explain_cron("*/15 * * * *").as_deref(),
            Some("Every 15 minutes")
        );
        assert_eq!(
            extra::explain_cron("0 9 * * MON-FRI").as_deref(),
            Some("At 09:00, on Mon–Fri")
        );
        assert_eq!(extra::explain_cron("1 2 3 4 5"), None);
        // cURL parsing: attached flags, multiple -d, -G, -I, -o, Windows path in -d, -F rejected.
        let curl = extra::curl_to_json(
            "curl -XPOST https://api.test/v1 -H 'Authorization: Bearer tok' -d 'a=1' -d 'b=2'",
        )
        .expect("curl json");
        assert!(curl.contains("\"method\": \"POST\""));
        assert!(curl.contains("\"body\": \"a=1&b=2\""));
        let curl_get = extra::curl_to_json("curl -G -d q=1 -o https://out.test https://a.b")
            .expect("curl get");
        assert!(curl_get.contains("\"method\": \"GET\""));
        assert!(curl_get.contains("https://a.b?q=1"));
        let curl_win = extra::curl_to_json(r#"curl -d "C:\new" https://a.b"#).expect("win");
        assert!(curl_win.contains(r#"C:\\new"#));
        assert_eq!(extra::curl_to_json("curl -F file=@a.txt https://a.b"), None);
        // TSV (2+ rows) and CSV (3+ rows), NOT 2-line prose.
        let md = extra::table_to_markdown("Name\tRole\nNour\tDev").expect("md table");
        assert_eq!(md, "| Name | Role |\n| --- | --- |\n| Nour | Dev |");
        assert_eq!(extra::table_to_markdown("Hello, world\nBye, now"), None);
        let tj = extra::table_to_json("Name,Role\nNour,Dev\nAli,QA").expect("json table");
        assert!(tj.contains("\"Name\": \"Nour\""));
        // Mask secrets: passwords, Basic auth, cards, URL creds, Arabic phones; keep IPv4 intact!
        let masked = extra::mask_secrets(
            "user@example.com password=secret123 AWS_SECRET_ACCESS_KEY=abcd1234 Authorization: Basic dXNlcjpwdw== sk_live_1234567890abcdef glpat-abcdefghijkl 4111 1111 1111 1111 postgres://alice:pw@db.local +966 50 123 4567 0501234567 ip=192.168.100.200",
        )
        .expect("masked");
        assert!(!masked.contains("user@example.com"));
        assert!(!masked.contains("secret123"));
        assert!(!masked.contains("abcd1234"));
        assert!(!masked.contains("dXNlcjpwdw=="));
        assert!(!masked.contains("sk_live_"));
        assert!(!masked.contains("glpat-"));
        assert!(!masked.contains("4111"));
        assert!(!masked.contains("alice:pw"));
        assert!(!masked.contains("0501234567"));
        assert!(
            masked.contains("192.168.100.200"),
            "IPv4 must stay intact: {masked}"
        );
        assert_eq!(
            extra::url_to_curl("https://example.com/$(whoami)"),
            "curl -i 'https://example.com/$(whoami)'"
        );
        assert_eq!(
            extra::url_path("https://example.com/blog/post-1?x=2").as_deref(),
            Some("/blog/post-1")
        );
        assert_eq!(
            extra::url_defang("https://evil.example.com/a.b"),
            "hxxps://evil[.]example[.]com/a.b"
        );
        assert_eq!(
            extra::url_refang("hxxps://evil[.]example[.]com/a.b").as_deref(),
            Some("https://evil.example.com/a.b")
        );
        assert_eq!(
            extra::file_wsl_path(r"D:\clipboard-manager\src\main.rs").as_deref(),
            Some("/mnt/d/clipboard-manager/src/main.rs")
        );
        // Trim uniform white border around a 10x10 image with a 4x4 colored center.
        let mut rgba = image::RgbaImage::from_pixel(10, 10, image::Rgba([255, 255, 255, 255]));
        for y in 3..7 {
            for x in 3..7 {
                rgba.put_pixel(x, y, image::Rgba([10, 20, 30, 255]));
            }
        }
        let trimmed = extra::trim_image_borders(&image::DynamicImage::ImageRgba8(rgba))
            .expect("trimmed image");
        assert_eq!(trimmed.dimensions(), (4, 4));
        // Preset serialization roundtrip.
        assert_eq!(
            ClipTransform::from_stable_id(ClipTransform::MaskSecrets.stable_id()),
            Some(ClipTransform::MaskSecrets)
        );
    }
}
