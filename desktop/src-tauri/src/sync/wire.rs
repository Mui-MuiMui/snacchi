//! 端末どうしの通信の形（architecture.md §4.11）。QR コードで渡した鍵を、持っている相手とだけ話す。
//!
//! 1. スマホ → PC：`hello`（乱数と、鍵を持つ証明）。UDP で PC を探すときと、TCP でつないだときの両方で送る
//! 2. PC → スマホ：`here`（乱数と、鍵を持つ証明）。鍵が合わなければ、何も返さない
//! 3. TCP では、2 つの乱数から作った、その回だけの鍵で暗号化した `frame` を送り合う
//!
//! PC で何かを変えたときは、開いているスマホに UDP で `news` を送る。スマホはそれを見て、1 から始める
//!
//! Android 版の `Wire.kt` と同じで、`adapters/fixtures/sync/wire.json` で突き合わせる。

use std::io;

use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use ring::hmac;
use ring::rand::{SecureRandom, SystemRandom};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const MAGIC: &[u8; 4] = b"SNC1";
const RANDOM: usize = 16;
/// `hello` と `here` の大きさ
pub const GREETING: usize = 4 + RANDOM + 32;
/// 1 つの `frame` の上限。一覧が 1 万件あっても収まる
const MAX_FRAME: usize = 16 * 1024 * 1024;

pub type Key = [u8; 32];
pub type Greeting = [u8; GREETING];

pub fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    SystemRandom::new()
        .fill(&mut bytes)
        .expect("OS の乱数は必ず取れる");
    bytes
}

fn mac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let key = hmac::Key::new(hmac::HMAC_SHA256, key);
    let tag = hmac::sign(&key, &parts.concat());
    tag.as_ref().try_into().expect("SHA-256 は 32 バイト")
}

fn greeting(key: &Key, random: &[u8; RANDOM], label: &[u8], before: &[u8]) -> Greeting {
    let proof = mac(&mac(key, &[b"auth"]), &[label, before, random]);
    let mut out = [0; GREETING];
    out[..4].copy_from_slice(MAGIC);
    out[4..4 + RANDOM].copy_from_slice(random);
    out[4 + RANDOM..].copy_from_slice(&proof);
    out
}

/// 鍵を持つ相手からのものなら、その乱数を返す
fn check(key: &Key, bytes: &[u8], label: &[u8], before: &[u8]) -> Option<[u8; RANDOM]> {
    let random = bytes.strip_prefix(MAGIC)?.get(..RANDOM)?;
    let proof = bytes.get(4 + RANDOM..GREETING)?;
    let auth = hmac::Key::new(hmac::HMAC_SHA256, &mac(key, &[b"auth"]));
    hmac::verify(&auth, &[label, before, random].concat(), proof).ok()?;
    (bytes.len() == GREETING).then(|| random.try_into().expect("長さは上で決めた"))
}

/// PC で変わったことを知らせる。古いものを送り直されても分かるように、乱数のはじめの 8 バイトを時刻（UNIX 時間の秒）にする
pub fn news(key: &Key, now: u64, random: [u8; RANDOM]) -> Greeting {
    let mut stamp = random;
    stamp[..8].copy_from_slice(&now.to_be_bytes());
    greeting(key, &stamp, b"news", b"")
}

/// PC の側。`hello` が正しければ、返す `here` と、このあとの通信に使う鍵を作る
pub fn answer(key: &Key, hello: &[u8], random: [u8; RANDOM]) -> Option<(Greeting, Channel)> {
    let theirs = check(key, hello, b"hello", b"")?;
    let here = greeting(key, &random, b"here", &theirs);
    let channel = Channel {
        send: Cipher::new(mac(key, &[b"down", &theirs, &random])),
        receive: Cipher::new(mac(key, &[b"up", &theirs, &random])),
    };
    Some((here, channel))
}

struct Cipher {
    key: LessSafeKey,
    /// 同じ鍵で同じ番号を 2 回使わない。鍵は通信のたびに変わる
    count: u64,
}

impl Cipher {
    fn new(key: [u8; 32]) -> Self {
        let key = UnboundKey::new(&AES_256_GCM, &key).expect("長さは決まっている");
        Self {
            key: LessSafeKey::new(key),
            count: 0,
        }
    }

    fn nonce(&mut self) -> Nonce {
        let mut bytes = [0; 12];
        bytes[4..].copy_from_slice(&self.count.to_be_bytes());
        self.count += 1;
        Nonce::assume_unique_for_key(bytes)
    }
}

/// 暗号化した通信
pub struct Channel {
    send: Cipher,
    receive: Cipher,
}

impl Channel {
    fn seal(&mut self, plain: &[u8]) -> Vec<u8> {
        let nonce = self.send.nonce();
        let mut data = plain.to_vec();
        self.send
            .key
            .seal_in_place_append_tag(nonce, Aad::empty(), &mut data)
            .expect("上限より短い");
        let len = u32::try_from(data.len()).expect("上限より短い");
        [&len.to_be_bytes()[..], &data].concat()
    }

    pub async fn send(
        &mut self,
        to: &mut (impl AsyncWrite + Unpin),
        plain: &[u8],
    ) -> io::Result<()> {
        if plain.len() > MAX_FRAME - 16 {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        to.write_all(&self.seal(plain)).await
    }

    pub async fn receive(&mut self, from: &mut (impl AsyncRead + Unpin)) -> io::Result<Vec<u8>> {
        let len = from.read_u32().await? as usize;
        if len > MAX_FRAME {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut data = vec![0; len];
        from.read_exact(&mut data).await?;
        let nonce = self.receive.nonce();
        let opened = self
            .receive
            .key
            .open_in_place(nonce, Aad::empty(), &mut data);
        let plain = opened
            .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?
            .len();
        data.truncate(plain);
        Ok(data)
    }
}

/// スマホの側。テストで使う
#[cfg(test)]
pub mod phone {
    use super::*;

    pub fn hello(key: &Key, random: &[u8; RANDOM]) -> Greeting {
        greeting(key, random, b"hello", b"")
    }

    pub fn open(key: &Key, mine: &[u8; RANDOM], here: &[u8]) -> Option<Channel> {
        let theirs = check(key, here, b"here", mine)?;
        Some(Channel {
            send: Cipher::new(mac(key, &[b"up", mine, &theirs])),
            receive: Cipher::new(mac(key, &[b"down", mine, &theirs])),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    const SAMPLE: &str = include_str!("../../../../adapters/fixtures/sync/wire.json");

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn the_bytes_match_the_android_side() {
        let key: Key = std::array::from_fn(|i| i as u8);
        let (phone, pc) = ([0x11; RANDOM], [0x22; RANDOM]);
        let hello = phone::hello(&key, &phone);
        let (here, mut down) = answer(&key, &hello, pc).unwrap();
        let mut up = phone::open(&key, &phone, &here).unwrap();
        let written = json!({
            "key": hex(&key), "phone_random": hex(&phone), "pc_random": hex(&pc),
            "hello": hex(&hello), "here": hex(&here), "news": hex(&news(&key, 1_798_800_000, pc)),
            "up": [hex(&up.seal("一覧".as_bytes())), hex(&up.seal(b""))],
            "down": [hex(&down.seal("一覧".as_bytes())), hex(&down.seal(b""))],
        });
        let sample: Value = serde_json::from_str(SAMPLE).unwrap();
        assert_eq!(written, sample, "{written:#}");
    }

    #[test]
    fn a_stranger_gets_no_answer() {
        let (key, other) = ([1; 32], [2; 32]);
        let hello = phone::hello(&key, &[3; RANDOM]);
        assert!(answer(&other, &hello, [4; RANDOM]).is_none());
        assert!(answer(&key, &hello[..GREETING - 1], [4; RANDOM]).is_none());
        let (here, _) = answer(&key, &hello, [4; RANDOM]).unwrap();
        assert!(phone::open(&key, &[3; RANDOM], &here).is_some());
        // 前に記録した返事を使い回しても、通らない
        assert!(phone::open(&key, &[5; RANDOM], &here).is_none());
        assert!(phone::open(&other, &[3; RANDOM], &here).is_none());
    }

    #[test]
    fn a_changed_frame_is_refused() {
        let key = [1; 32];
        let hello = phone::hello(&key, &[3; RANDOM]);
        let (here, mut down) = answer(&key, &hello, [4; RANDOM]).unwrap();
        let mut frame = down.seal(b"list");
        let read = |frame: Vec<u8>| {
            let mut up = phone::open(&key, &[3; RANDOM], &here).unwrap();
            tauri::async_runtime::block_on(async move { up.receive(&mut frame.as_slice()).await })
        };
        assert_eq!(read(frame.clone()).unwrap(), b"list");
        frame[6] ^= 1;
        assert!(read(frame).is_err());
        assert!(read(u32::MAX.to_be_bytes().to_vec()).is_err());
    }
}
