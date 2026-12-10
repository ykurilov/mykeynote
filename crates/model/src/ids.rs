use serde::{Deserialize, Serialize};
use ts_rs::TS;

macro_rules! id_type {
    ($(#[$doc:meta])* $name:ident, $prefix:literal) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl $name {
            /// Новый случайный идентификатор вида `prefix_xxxxxxxxxx`.
            pub fn random() -> Self {
                Self(format!(concat!($prefix, "_{}"), short_random()))
            }
            /// Идентификатор из строки-зерна: одно зерно — один id. Нужен там,
            /// где ядро создаёт объект само, а пробная и настоящая правка
            /// должны получить одинаковые id.
            pub fn derived(seed: &str) -> Self {
                Self(format!(concat!($prefix, "_{}"), short_hash(seed)))
            }
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl From<&str> for $name {
            fn from(s: &str) -> Self {
                Self(s.to_string())
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

/// 10 знаков base36 от FNV-1a 64 строки.
fn short_hash(seed: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in seed.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    (0..10)
        .map(|_| {
            let d = DIGITS[(h % 36) as usize] as char;
            h /= 36;
            d
        })
        .collect()
}

fn short_random() -> String {
    const ALPHABET: [char; 36] = [
        '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h',
        'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's', 't', 'u', 'v', 'w', 'x', 'y', 'z',
    ];
    nanoid::nanoid!(10, &ALPHABET)
}

id_type!(/// Слайд.
    SlideId, "s");
id_type!(/// Объект на слайде или в макете.
    ObjectId, "o");
id_type!(/// Макет (мастер-слайд) темы.
    LayoutId, "l");
id_type!(/// Тема оформления.
    ThemeId, "t");
id_type!(/// Шаг появления объекта (build).
    BuildId, "b");
id_type!(/// Комментарий к слайду.
    CommentId, "c");

/// Медиафайл внутри документа. Это SHA-256 содержимого в hex: одинаковые
/// файлы хранятся один раз.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(transparent)]
pub struct MediaId(pub String);

impl MediaId {
    pub fn for_bytes(bytes: &[u8]) -> Self {
        use sha2::{Digest, Sha256};
        let digest = Sha256::digest(bytes);
        let mut hex = String::with_capacity(64);
        for b in digest.iter() {
            hex.push_str(&format!("{b:02x}"));
        }
        Self(hex)
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for MediaId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
