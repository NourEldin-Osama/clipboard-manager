//! Embedding backends and vector scoring.

pub mod local;
pub mod programs;
pub mod server;

use anyhow::Result;
use image::DynamicImage;

/// A single dense vector, or one vector per token/patch (ColBERT / ColPali style).
/// Vectors are always L2-normalised; multi-vectors are stored contiguously.
#[derive(Clone, Debug, PartialEq)]
pub enum Embedding {
    Dense(Vec<f32>),
    Multi { dims: usize, data: Vec<f32> },
}

impl Embedding {
    pub fn dense(mut v: Vec<f32>, truncate: usize) -> Self {
        if truncate > 0 && v.len() > truncate {
            v.truncate(truncate);
        }
        normalize(&mut v);
        Embedding::Dense(v)
    }

    pub fn multi(vs: Vec<Vec<f32>>, truncate: usize) -> Self {
        let mut dims = 0;
        let mut data = Vec::new();
        for mut v in vs {
            if truncate > 0 && v.len() > truncate {
                v.truncate(truncate);
            }
            if dims == 0 {
                dims = v.len();
                data.reserve(dims);
            }
            if v.len() == dims {
                normalize(&mut v);
                data.extend_from_slice(&v);
            }
        }
        Embedding::Multi { dims, data }
    }

    /// Wraps pre-normalized row vectors into a contiguous `Embedding::Multi`.
    #[cfg(test)]
    pub fn from_rows(vs: Vec<Vec<f32>>) -> Self {
        let dims = vs.first().map_or(0, Vec::len);
        let mut data = Vec::with_capacity(dims * vs.len());
        for v in vs {
            debug_assert_eq!(v.len(), dims);
            data.extend_from_slice(&v);
        }
        Embedding::Multi { dims, data }
    }

    /// Returns `(dims, rows)`.
    pub fn shape(&self) -> (usize, usize) {
        match self {
            Embedding::Dense(v) => (v.len(), 1),
            Embedding::Multi { dims, data } => (*dims, data.len().checked_div(*dims).unwrap_or(0)),
        }
    }

    /// Similarity in roughly [-1, 1]. Multi-vector pairs use late-interaction
    /// MaxSim averaged over query vectors so scores stay comparable.
    pub fn score(&self, doc: &Embedding) -> f32 {
        match (self, doc) {
            (Embedding::Dense(q), Embedding::Dense(d)) => dot(q, d),
            (Embedding::Dense(q), Embedding::Multi { dims, data }) => {
                if *dims == 0 {
                    return f32::MIN;
                }
                data.chunks_exact(*dims)
                    .map(|d| dot(q, d))
                    .fold(f32::MIN, f32::max)
            }
            (Embedding::Multi { dims, data }, Embedding::Dense(d)) => {
                if *dims == 0 || data.is_empty() {
                    return 0.0;
                }
                let rows = data.chunks_exact(*dims);
                let count = rows.len().max(1) as f32;
                rows.map(|q| dot(q, d)).sum::<f32>() / count
            }
            (
                Embedding::Multi {
                    dims: q_dims,
                    data: q_data,
                },
                Embedding::Multi {
                    dims: d_dims,
                    data: d_data,
                },
            ) => {
                if *q_dims == 0 || *d_dims == 0 || q_data.is_empty() || d_data.is_empty() {
                    return 0.0;
                }
                let q_rows = q_data.chunks_exact(*q_dims);
                let count = q_rows.len().max(1) as f32;
                let total: f32 = q_rows
                    .map(|q| {
                        d_data
                            .chunks_exact(*d_dims)
                            .map(|d| dot(q, d))
                            .fold(f32::MIN, f32::max)
                    })
                    .sum();
                total / count
            }
        }
    }

    /// Layout: tag u8 (0 dense, 1 multi), u32 rows, u32 dims, then f32 LE.
    pub fn to_bytes(&self) -> Vec<u8> {
        let (tag, dims, rows, slice): (u8, usize, usize, &[f32]) = match self {
            Embedding::Dense(v) => (0, v.len(), 1, v.as_slice()),
            Embedding::Multi { dims, data } => {
                let rows = data.len().checked_div(*dims).unwrap_or(0);
                (1, *dims, rows, data.as_slice())
            }
        };
        let mut out = Vec::with_capacity(9 + slice.len() * 4);
        out.push(tag);
        out.extend_from_slice(&(rows as u32).to_le_bytes());
        out.extend_from_slice(&(dims as u32).to_le_bytes());
        for x in slice {
            out.extend_from_slice(&x.to_le_bytes());
        }
        out
    }

    pub fn from_bytes(b: &[u8]) -> Option<Self> {
        if b.len() < 9 {
            return None;
        }
        let rows = u32::from_le_bytes(b[1..5].try_into().ok()?) as usize;
        let dims = u32::from_le_bytes(b[5..9].try_into().ok()?) as usize;
        let body = &b[9..];
        let count = rows.checked_mul(dims)?;
        if body.len() != count.checked_mul(4)? {
            return None;
        }
        let data: Vec<f32> = body
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect();
        match b[0] {
            0 => Some(Embedding::Dense(data)),
            1 => Some(Embedding::Multi { dims, data }),
            _ => None,
        }
    }
}

pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len());
    let (a, b) = (&a[..n], &b[..n]);
    let (mut s0, mut s1, mut s2, mut s3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let (ac, ar) = a.as_chunks::<4>();
    let (bc, br) = b.as_chunks::<4>();
    for (x, y) in ac.iter().zip(bc) {
        s0 += x[0] * y[0];
        s1 += x[1] * y[1];
        s2 += x[2] * y[2];
        s3 += x[3] * y[3];
    }
    let tail: f32 = ar.iter().zip(br).map(|(x, y)| x * y).sum();
    (s0 + s1) + (s2 + s3) + tail
}

pub fn normalize(v: &mut [f32]) {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n > 0.0 {
        v.iter_mut().for_each(|x| *x /= n);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextRole {
    Query,
    Document,
}

pub trait Embedder: Send {
    /// Stable key embeddings are stored under; changes when the model or
    /// anything affecting its vectors (prefixes, truncation) changes.
    fn key(&self) -> String;
    fn supports_images(&self) -> bool;
    fn embed_texts(&mut self, texts: &[String], role: TextRole) -> Result<Vec<Embedding>>;
    fn embed_image(&mut self, img: &DynamicImage) -> Result<Embedding>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_roundtrip() {
        let d = Embedding::dense(vec![3.0, 4.0], 0);
        assert_eq!(Embedding::from_bytes(&d.to_bytes()), Some(d));
        let m = Embedding::multi(vec![vec![1.0, 0.0], vec![0.0, 2.0]], 0);
        assert_eq!(m.shape(), (2, 2));
        assert_eq!(Embedding::from_bytes(&m.to_bytes()), Some(m));
    }

    #[test]
    fn maxsim_and_unrolled_dot() {
        let q = Embedding::multi(vec![vec![1.0, 0.0], vec![0.0, 1.0]], 0);
        let d = Embedding::multi(vec![vec![1.0, 0.0], vec![0.0, 1.0], vec![-1.0, 0.0]], 0);
        assert!((q.score(&d) - 1.0).abs() < 1e-6);
        let t = Embedding::dense(vec![1.0, 1.0, 5.0], 2);
        assert_eq!(t, Embedding::dense(vec![1.0, 1.0], 0));
        let a = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
        let b = [0.5, -1.0, 2.0, 0.25, 3.0, -0.5, 1.0];
        let expected: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
        assert!((dot(&a, &b) - expected).abs() < 1e-5);
    }
}
