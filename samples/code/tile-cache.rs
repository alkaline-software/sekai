//! A least-recently-used cache for map tiles, with borrowed keys, a loader
//! trait with an async method, and a small query layer over SQLite-style SQL.
//!
//! ```
//! # use tile_cache::*;
//! let mut cache: TileCache<'_, Vec<u8>> = TileCache::with_capacity(2);
//! cache.put(TileKey::new("osm", 3, 4, 2), vec![0u8; 16]);
//! assert!(cache.get(&TileKey::new("osm", 3, 4, 2)).is_some());
//! ```

#![allow(dead_code)]
#![warn(missing_debug_implementations, rust_2018_idioms)]

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::{self, Debug, Display};
use std::future::Future;
use std::hash::{Hash, Hasher};
use std::pin::Pin;

/* A block comment /* with a nested one */ still inside the outer comment. */

/// Builds a `TileKey` from `layer/z/x/y`, at compile time when it can.
#[allow(unused_macros)]
macro_rules! tile {
    ($layer:literal / $z:literal / $x:literal / $y:literal) => {
        $crate::TileKey::new($layer, $z, $x, $y)
    };
    ($layer:expr, $($coord:expr),+ $(,)?) => {{
        let c = [$($coord as u32),+];
        $crate::TileKey::new($layer, c[0] as u8, c[1], c[2])
    }};
}

/// Repeats an impl of `Weigh` for every listed type, with its size rule.
macro_rules! impl_weigh {
    ($($t:ty => |$v:ident| $body:expr);* $(;)?) => {
        $(impl Weigh for $t {
            #[inline]
            fn weight(&self) -> usize { let $v = self; $body }
        })*
    };
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TileKey<'a> {
    pub layer: Cow<'a, str>,
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

impl<'a> TileKey<'a> {
    pub fn new(layer: impl Into<Cow<'a, str>>, z: u8, x: u32, y: u32) -> Self {
        Self { layer: layer.into(), z, x, y }
    }

    pub fn into_owned(self) -> TileKey<'static> {
        TileKey { layer: Cow::Owned(self.layer.into_owned()), ..self }
    }

    /// The parent tile one zoom level out, or `None` at z = 0.
    pub fn parent(&self) -> Option<TileKey<'a>> {
        (self.z > 0).then(|| TileKey { layer: self.layer.clone(), z: self.z - 1, x: self.x >> 1, y: self.y >> 1 })
    }
}

impl Hash for TileKey<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.layer.as_ref().hash(state);
        ((self.z as u64) << 56 | (self.x as u64) << 28 | self.y as u64).hash(state);
    }
}

impl Display for TileKey<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{layer}/{z}/{x}/{y}", layer = self.layer, z = self.z, x = self.x, y = self.y)
    }
}

pub trait Weigh {
    fn weight(&self) -> usize;
}

impl_weigh! {
    Vec<u8> => |v| v.len();
    String  => |s| s.len();
    [u8; 4] => |_a| 4;
}

#[derive(Debug)]
struct Entry<V> {
    value: V,
    tick: u64,
}

#[derive(Debug)]
pub struct TileCache<'k, V> {
    map: HashMap<TileKey<'k>, Entry<V>>,
    capacity: usize,
    tick: u64,
    pub hits: u64,
    pub misses: u64,
}

impl<'k, V> TileCache<'k, V>
where
    V: Weigh + Debug,
{
    pub fn with_capacity(capacity: usize) -> Self {
        assert!(capacity > 0, "a cache of zero tiles holds nothing");
        Self { map: HashMap::with_capacity(capacity), capacity, tick: 0, hits: 0, misses: 0 }
    }

    pub fn get<'q>(&'q mut self, key: &TileKey<'_>) -> Option<&'q V>
    where
        'k: 'q,
    {
        self.tick += 1;
        let tick = self.tick;
        // A lookup by a key with a shorter lifetime: compare by value.
        let found = self.map.iter_mut().find(|(k, _)| k.layer == key.layer && (k.z, k.x, k.y) == (key.z, key.x, key.y));
        match found {
            Some((_, entry)) => {
                entry.tick = tick;
                self.hits += 1;
                Some(&entry.value)
            }
            None => {
                self.misses += 1;
                None
            }
        }
    }

    pub fn put(&mut self, key: TileKey<'k>, value: V) -> Option<V> {
        if self.map.len() >= self.capacity && !self.map.contains_key(&key) {
            self.evict_one();
        }
        self.tick += 1;
        self.map.insert(key, Entry { value, tick: self.tick }).map(|e| e.value)
    }

    fn evict_one(&mut self) {
        if let Some(oldest) = self.map.iter().min_by_key(|(_, e)| e.tick).map(|(k, _)| k.clone()) {
            self.map.remove(&oldest);
        }
    }

    pub fn total_weight(&self) -> usize {
        self.map.values().map(|e| e.value.weight()).sum()
    }
}

// ---- loading -------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum LoadError {
    NotFound { key: String },
    Http { status: u16, body: String },
    Corrupt(&'static str),
}

impl Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound { key } => write!(f, "tile {key} not found"),
            Self::Http { status: s @ 500..=599, .. } => write!(f, "server error {s}, try again later"),
            Self::Http { status, body } if body.len() > 80 => write!(f, "HTTP {status}: {}…", &body[..80]),
            Self::Http { status, body } => write!(f, "HTTP {status}: {body}"),
            Self::Corrupt(why) => write!(f, "corrupt tile: {why}"),
        }
    }
}

impl std::error::Error for LoadError {}

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait Loader: Send + Sync {
    fn load<'a>(&'a self, key: &'a TileKey<'_>) -> BoxFuture<'a, Result<Vec<u8>, LoadError>>;
}

pub async fn fetch_with_fallback<'k, L>(cache: &mut TileCache<'k, Vec<u8>>, loader: &L, key: TileKey<'k>) -> Result<usize, LoadError>
where
    L: Loader + ?Sized,
{
    if let Some(v) = cache.get(&key) {
        return Ok(v.len());
    }
    let mut current = Some(key.clone());
    while let Some(k) = current {
        match loader.load(&k).await {
            Ok(bytes) if bytes.starts_with(b"\x89PNG\r\n\x1a\n") => {
                let n = bytes.len();
                cache.put(k, bytes);
                return Ok(n);
            }
            Ok(_) => return Err(LoadError::Corrupt("missing PNG signature")),
            Err(LoadError::NotFound { .. }) => current = k.parent(),
            Err(e) => return Err(e),
        }
    }
    Err(LoadError::NotFound { key: key.to_string() })
}

// ---- the index on disk ---------------------------------------------------

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS tiles (
    layer TEXT    NOT NULL,          -- "osm", "satellite", "地形"
    z     INTEGER NOT NULL CHECK (z BETWEEN 0 AND 22),
    x     INTEGER NOT NULL,
    y     INTEGER NOT NULL,
    data  BLOB    NOT NULL,
    etag  TEXT,
    PRIMARY KEY (layer, z, x, y)
) WITHOUT ROWID;
"#;

pub fn select_stale(layer: &str, older_than_days: u32) -> String {
    format!("SELECT layer, z, x, y FROM tiles WHERE layer = '{}' AND fetched_at < datetime('now', '-{older_than_days} days') ORDER BY z DESC, x, y LIMIT 500", layer.replace('\'', "''"))
}

pub const ATTRIBUTION: &str = "Map data from the Harbor City open survey, licensed CC BY 4.0; elevation from the Coastal Relief Model; imagery tiles rendered by the Spoke City tile farm at zoom levels 0 to 19, cached on this device for up to 30 days and refreshed when the server's ETag changes, whichever comes first.";

pub const LABELS: [(&str, &str); 6] = [
    ("en", "Map tiles"), ("zh", "地图瓦片"), ("ja", "地図タイル"),
    ("ko", "지도 타일"), ("ar", "مربعات الخريطة"), ("emoji", "🗺️ \u{1F9ED}"),
];

pub const ESCAPES: &str = "tab\t newline\n cr\r nul\0 quote\" backslash\\ hex\x7f unicode\u{00e9}\u{10FFFF}";
pub const RAW_WITH_HASHES: &str = r##"a raw string holding "# and even r#"..."# without ending"##;
pub const BYTES: &[u8] = br"C:\tiles\osm\3\4\2.png";
pub const C_STRING: &std::ffi::CStr = c"tiles.sqlite";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evicts_least_recently_used() {
        let mut c: TileCache<'_, Vec<u8>> = TileCache::with_capacity(2);
        c.put(tile!("osm" / 1 / 0 / 0), vec![1]);
        c.put(tile!("osm", 1, 1, 0), vec![2, 2]);
        assert!(c.get(&tile!("osm" / 1 / 0 / 0)).is_some());
        c.put(tile!("osm" / 1 / 1 / 1), vec![3, 3, 3]);
        assert!(c.get(&tile!("osm", 1, 1, 0)).is_none(), "the untouched tile should go first");
        assert_eq!(c.total_weight(), 4);
    }

    #[test]
    fn parent_walks_to_the_root() {
        let k = TileKey::new("osm", 2, 3, 1);
        let chain: Vec<_> = std::iter::successors(Some(k), TileKey::parent).map(|k| k.to_string()).collect();
        assert_eq!(chain, ["osm/2/3/1", "osm/1/1/0", "osm/0/0/0"]);
    }
}
