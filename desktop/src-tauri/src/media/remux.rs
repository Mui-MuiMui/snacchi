//! MPEG-TS から mp4 への詰め替え。H.264 の映像と AAC の音声だけを読み、中身は作り直さない。
//! Windows の Media Foundation は、実際の動画のコマを途中で切って渡してくるので使わない。

use crate::lang::tr;

/// TS の時刻の単位（1 秒 = 90000）。映像と mp4 全体の時刻にも使う
const CLOCK: u32 = 90_000;
const PACKET: usize = 188;
const AAC_FRAME: u32 = 1024;
const AAC_RATES: [u32; 13] = [
    96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350,
];

pub fn ts_to_mp4(ts: &[u8]) -> Result<Vec<u8>, &'static str> {
    let streams = demux(ts)?;
    let mut tracks = vec![video_track(&streams.video)?];
    tracks.extend(audio_track(&streams.audio)?);
    Ok(write_mp4(&tracks))
}

/// 1 コマ。時刻は、そのトラックの単位
struct Sample {
    data: Vec<u8>,
    dts: i64,
    /// 見せる時刻 - dts
    shift: i64,
    key: bool,
}

struct Track {
    samples: Vec<Sample>,
    timescale: u32,
    /// 最後のコマの長さ
    tail: i64,
    size: (u16, u16),
    /// `stsd` の中身
    entry: Vec<u8>,
}

impl Track {
    fn is_video(&self) -> bool {
        self.size.0 > 0
    }

    fn duration(&self) -> i64 {
        let ends = |s: &Sample| s.dts - self.samples[0].dts;
        self.samples.last().map_or(0, ends) + self.tail
    }

    /// 見せ始める時刻（`CLOCK` の単位）
    fn starts_at(&self) -> i64 {
        let first = &self.samples[0];
        (first.dts + first.shift) * i64::from(CLOCK) / i64::from(self.timescale)
    }
}

// ---------------------------------------------------------------- 読む

/// 時刻の付いたひとかたまり
struct Pes {
    pts: i64,
    dts: i64,
    data: Vec<u8>,
}

#[derive(Default)]
struct Streams {
    video: Vec<Pes>,
    audio: Vec<Pes>,
}

fn demux(ts: &[u8]) -> Result<Streams, &'static str> {
    let mut out = Streams::default();
    let (mut pmt, mut video, mut audio) = (None, None, None);
    for packet in ts.as_chunks::<PACKET>().0 {
        if packet[0] != 0x47 {
            return Err(tr(
                "動画のデータが壊れています",
                "the video data is corrupted",
            ));
        }
        if packet[3] & 0xc0 != 0 {
            return Err(tr("暗号化された動画です", "the video is encrypted"));
        }
        let starts = packet[1] & 0x40 != 0;
        let pid = u16::from(packet[1] & 0x1f) << 8 | u16::from(packet[2]);
        let body = match packet[3] >> 4 & 3 {
            1 => &packet[4..],
            3 => packet.get(5 + usize::from(packet[4])..).unwrap_or(&[]),
            _ => continue,
        };
        if pid == 0 && starts {
            pmt = section(body).and_then(|s| Some(be16(s.get(10..12)?) & 0x1fff));
        } else if Some(pid) == pmt && starts {
            for (kind, pid) in section(body).map(streams_in).unwrap_or_default() {
                match kind {
                    0x1b => video = video.or(Some(pid)),
                    0x0f => audio = audio.or(Some(pid)),
                    _ => {}
                }
            }
        } else if Some(pid) == video {
            append(&mut out.video, body, starts)?;
        } else if Some(pid) == audio {
            append(&mut out.audio, body, starts)?;
        }
    }
    Ok(out)
}

/// 表（PAT、PMT）の 1 つ分。最後の CRC は除く。1 つのパケットに収まるものだけを読む
fn section(body: &[u8]) -> Option<&[u8]> {
    let s = body.get(1 + usize::from(*body.first()?)..)?;
    let len = usize::from(be16(s.get(1..3)?) & 0xfff);
    s.get(..(3 + len).checked_sub(4)?)
}

/// PMT にある、ストリームの種類と PID
fn streams_in(s: &[u8]) -> Vec<(u8, u16)> {
    let mut out = Vec::new();
    let mut at = 12 + s.get(10..12).map_or(0, |b| usize::from(be16(b) & 0xfff));
    while let Some(e) = s.get(at..at + 5) {
        out.push((e[0], be16(&e[1..3]) & 0x1fff));
        at += 5 + usize::from(be16(&e[3..5]) & 0xfff);
    }
    out
}

fn append(list: &mut Vec<Pes>, body: &[u8], starts: bool) -> Result<(), &'static str> {
    if !starts {
        // 頭のないものは、途中から始まっている分なので捨てる
        if let Some(last) = list.last_mut() {
            last.data.extend_from_slice(body);
        }
        return Ok(());
    }
    let pes = parse_pes(body).ok_or(tr(
        "タイムスタンプのない動画です",
        "the video has no timestamps",
    ))?;
    list.push(pes);
    Ok(())
}

fn parse_pes(b: &[u8]) -> Option<Pes> {
    if b.get(..3)? != [0, 0, 1] || b.get(7)? & 0x80 == 0 {
        return None;
    }
    let time = |at: usize| -> Option<i64> {
        let t = b.get(at..at + 5)?;
        let part = |hi: u8, lo: u8| i64::from(u16::from(hi) << 8 | u16::from(lo)) >> 1;
        Some(i64::from(t[0] >> 1 & 7) << 30 | part(t[1], t[2]) << 15 | part(t[3], t[4]))
    };
    let pts = time(9)?;
    let dts = if b[7] & 0x40 != 0 { time(14)? } else { pts };
    let data = b.get(9 + usize::from(b[8])..)?.to_vec();
    Some(Pes { pts, dts, data })
}

fn be16(b: &[u8]) -> u16 {
    u16::from_be_bytes([b[0], b[1]])
}

// ---------------------------------------------------------------- 映像

fn video_track(list: &[Pes]) -> Result<Track, &'static str> {
    let (mut sps, mut pps): (Option<&[u8]>, Option<&[u8]>) = (None, None);
    let mut samples = Vec::with_capacity(list.len());
    for pes in list {
        let (mut data, mut key) = (Vec::with_capacity(pes.data.len() + 16), false);
        for nal in nals(&pes.data) {
            let set = match nal[0] & 0x1f {
                7 => &mut sps,
                8 => &mut pps,
                9 => continue, // 区切りの印
                kind => {
                    key |= kind == 5;
                    data.extend_from_slice(&(nal.len() as u32).to_be_bytes());
                    data.extend_from_slice(nal);
                    continue;
                }
            };
            if set.get_or_insert(nal) != &nal {
                return Err(tr(
                    "途中で映像の形式が変わる動画です",
                    "the video format changes partway through",
                ));
            }
        }
        if !data.is_empty() {
            let (dts, shift) = (pes.dts, pes.pts - pes.dts);
            samples.push(Sample {
                data,
                dts,
                shift,
                key,
            });
        }
    }
    let (Some(sps), Some(pps)) = (sps, pps) else {
        return Err(tr("H.264 の映像がありません", "no H.264 video found"));
    };
    let size = picture_size(sps).ok_or(tr("映像のサイズが分かりません", "unknown video size"))?;
    if samples.windows(2).any(|w| w[1].dts <= w[0].dts) {
        return Err(tr(
            "映像のタイムスタンプが逆行しています",
            "video timestamps go backward",
        ));
    }
    let tail = match samples.as_slice() {
        [] => return Err(tr("H.264 の映像がありません", "no H.264 video found")),
        [_] => i64::from(CLOCK) / 30,
        [.., a, b] => b.dts - a.dts,
    };
    Ok(Track {
        samples,
        timescale: CLOCK,
        tail,
        size,
        entry: avc1(size, sps, pps),
    })
}

/// `00 00 01` で区切られた中身
fn nals(data: &[u8]) -> Vec<&[u8]> {
    let mut starts: Vec<usize> = Vec::new();
    let mut i = 0;
    while i + 3 <= data.len() {
        if data[i..i + 3] == [0, 0, 1] {
            starts.push(i + 3);
            i += 3;
        } else {
            i += 1;
        }
    }
    let ends = starts.iter().skip(1).map(|s| s - 3).chain([data.len()]);
    starts
        .iter()
        .zip(ends)
        .map(|(&from, to)| {
            let nal = &data[from..to];
            &nal[..nal.iter().rposition(|b| *b != 0).map_or(0, |p| p + 1)]
        })
        .filter(|nal| !nal.is_empty())
        .collect()
}

struct Bits {
    bytes: Vec<u8>,
    at: usize,
}

impl Bits {
    fn bit(&mut self) -> Option<u32> {
        let b = self.bytes.get(self.at / 8)? >> (7 - self.at % 8) & 1;
        self.at += 1;
        Some(b.into())
    }

    fn bits(&mut self, n: u32) -> Option<u32> {
        (0..n).try_fold(0, |v, _| Some(v << 1 | self.bit()?))
    }

    /// 指数ゴロム符号
    fn ue(&mut self) -> Option<u32> {
        let mut zeros = 0;
        while self.bit()? == 0 {
            zeros += 1;
            if zeros > 31 {
                return None;
            }
        }
        Some((1 << zeros) - 1 + self.bits(zeros)?)
    }

    fn se(&mut self) -> Option<i32> {
        let v = self.ue()? as i32;
        Some(if v % 2 == 0 { -(v / 2) } else { v / 2 + 1 })
    }
}

/// SPS から、切り取ったあとの幅と高さを読む
fn picture_size(sps: &[u8]) -> Option<(u16, u16)> {
    // 00 00 の後ろの 03 は、区切りと見間違えないための詰め物
    let mut bytes = Vec::with_capacity(sps.len());
    for &b in sps.get(1..)? {
        if !(b == 3 && bytes.ends_with(&[0, 0])) {
            bytes.push(b);
        }
    }
    let profile = *bytes.first()?;
    let mut r = Bits { bytes, at: 24 };
    r.ue()?;
    let mut chroma = 1;
    if [100, 110, 122, 244, 44, 83, 86, 118, 128].contains(&profile) {
        chroma = r.ue()?;
        if chroma == 3 {
            r.bit()?;
        }
        r.ue()?;
        r.ue()?;
        r.bit()?;
        if r.bit()? == 1 {
            for i in 0..if chroma == 3 { 12 } else { 8 } {
                if r.bit()? == 1 {
                    let (mut last, mut next) = (8, 8);
                    for _ in 0..if i < 6 { 16 } else { 64 } {
                        if next != 0 {
                            next = (last + r.se()?) & 0xff;
                        }
                        last = if next == 0 { last } else { next };
                    }
                }
            }
        }
    }
    r.ue()?;
    match r.ue()? {
        0 => {
            r.ue()?;
        }
        1 => {
            r.bit()?;
            r.se()?;
            r.se()?;
            for _ in 0..r.ue()? {
                r.se()?;
            }
        }
        _ => {}
    }
    r.ue()?;
    r.bit()?;
    let width = (r.ue()?.checked_add(1)?).checked_mul(16)?;
    let map_height = r.ue()?.checked_add(1)?;
    let fields = 2 - r.bit()?;
    if fields == 2 {
        r.bit()?;
    }
    let height = map_height.checked_mul(16 * fields)?;
    r.bit()?;
    let (mut cut_x, mut cut_y) = (0u32, 0u32);
    if r.bit()? == 1 {
        let unit_x = if matches!(chroma, 1 | 2) { 2 } else { 1 };
        let unit_y = if chroma == 1 { 2 } else { 1 } * fields;
        cut_x = r.ue()?.checked_add(r.ue()?)?.checked_mul(unit_x)?;
        cut_y = r.ue()?.checked_add(r.ue()?)?.checked_mul(unit_y)?;
    }
    let fit = |v: u32, cut: u32| u16::try_from(v.checked_sub(cut)?).ok().filter(|v| *v > 0);
    Some((fit(width, cut_x)?, fit(height, cut_y)?))
}

// ---------------------------------------------------------------- 音声

/// 音声のない動画なら `None`
fn audio_track(list: &[Pes]) -> Result<Option<Track>, &'static str> {
    let mut samples: Vec<Sample> = Vec::new();
    let mut format: Option<(u8, u8, u8)> = None;
    let mut rest: Vec<u8> = Vec::new();
    for pes in list {
        // 前のかたまりから続いているコマの時刻は、前のコマの次
        let mut time = rest.is_empty().then_some(pes.pts);
        rest.extend_from_slice(&pes.data);
        let mut at = 0;
        while let Some(h) = rest.get(at..at + 7) {
            if h[0] != 0xff || h[1] & 0xf6 != 0xf0 {
                return Err(tr("AAC ではない音声です", "the audio isn’t AAC"));
            }
            let this = (
                (h[2] >> 6) + 1,
                h[2] >> 2 & 0xf,
                (h[2] & 1) << 2 | h[3] >> 6,
            );
            if *format.get_or_insert(this) != this {
                return Err(tr(
                    "途中で音声の形式が変わる動画です",
                    "the audio format changes partway through",
                ));
            }
            let rate = *AAC_RATES.get(usize::from(this.1)).ok_or(tr(
                "音声のサンプリング周波数が分かりません",
                "unknown audio sample rate",
            ))?;
            let len = usize::from(h[3] & 3) << 11 | usize::from(h[4]) << 3 | usize::from(h[5]) >> 5;
            let head = if h[1] & 1 == 0 { 9 } else { 7 };
            if len <= head {
                return Err(tr(
                    "音声のデータが壊れています",
                    "the audio data is corrupted",
                ));
            }
            let Some(frame) = rest.get(at + head..at + len) else {
                break;
            };
            let next = samples.last().map(|s| s.dts + i64::from(AAC_FRAME));
            let dts = match (time.take(), next) {
                // 時刻は丸められているので、ほぼ続いていれば、続きとして並べる
                (Some(pts), next) => {
                    let told = pts * i64::from(rate) / i64::from(CLOCK);
                    next.filter(|n| (told - n).abs() < i64::from(AAC_FRAME))
                        .unwrap_or(told)
                }
                (None, Some(next)) => next,
                (None, None) => 0,
            };
            if samples.last().is_some_and(|s| dts <= s.dts) {
                return Err(tr(
                    "音声のタイムスタンプが逆行しています",
                    "audio timestamps go backward",
                ));
            }
            samples.push(Sample {
                data: frame.to_vec(),
                dts,
                shift: 0,
                key: true,
            });
            at += len;
        }
        rest.drain(..at);
    }
    let Some((kind, index, channels)) = format.filter(|_| !samples.is_empty()) else {
        return Ok(None);
    };
    let rate = AAC_RATES[usize::from(index)];
    let config =
        (u16::from(kind) << 11 | u16::from(index) << 7 | u16::from(channels) << 3).to_be_bytes();
    Ok(Some(Track {
        samples,
        timescale: rate,
        tail: AAC_FRAME.into(),
        size: (0, 0),
        entry: mp4a(rate, channels, config),
    }))
}

// ---------------------------------------------------------------- 書く

fn boxed(name: &[u8; 4], parts: &[&[u8]]) -> Vec<u8> {
    let len = 8 + parts.iter().map(|p| p.len()).sum::<usize>();
    let mut out = Vec::with_capacity(len);
    out.extend_from_slice(&(len as u32).to_be_bytes());
    out.extend_from_slice(name);
    parts.iter().for_each(|p| out.extend_from_slice(p));
    out
}

fn words(list: &[u32]) -> Vec<u8> {
    list.iter().flat_map(|n| n.to_be_bytes()).collect()
}

const MATRIX: [u32; 9] = [0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x4000_0000];

fn avc1((width, height): (u16, u16), sps: &[u8], pps: &[u8]) -> Vec<u8> {
    let mut head = vec![0; 78];
    head[7] = 1;
    head[24..26].copy_from_slice(&width.to_be_bytes());
    head[26..28].copy_from_slice(&height.to_be_bytes());
    head[28..36].copy_from_slice(&words(&[0x48_0000; 2]));
    head[41] = 1;
    head[74..78].copy_from_slice(&[0, 0x18, 0xff, 0xff]);
    let sized = |set: &[u8]| [&(set.len() as u16).to_be_bytes()[..], set].concat();
    let mut config = vec![1, sps[1], sps[2], sps[3], 0xff, 0xe1];
    config.extend(sized(sps));
    config.push(1);
    config.extend(sized(pps));
    boxed(b"avc1", &[&head, &boxed(b"avcC", &[&config])])
}

fn mp4a(rate: u32, channels: u8, config: [u8; 2]) -> Vec<u8> {
    let mut head = vec![0; 28];
    head[7] = 1;
    head[17] = channels;
    head[19] = 16;
    head[24..28].copy_from_slice(&(rate.min(0xffff) << 16).to_be_bytes());
    #[rustfmt::skip]
    let esds = [
        0, 0, 0, 0,
        3, 25, 0, 0, 0,
        4, 17, 0x40, 0x15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        5, 2, config[0], config[1],
        6, 1, 2,
    ];
    boxed(b"mp4a", &[&head, &boxed(b"esds", &[&esds])])
}

/// 同じ値の続きをまとめた表
fn runs(values: impl Iterator<Item = u32>) -> Vec<u8> {
    let mut list: Vec<(u32, u32)> = Vec::new();
    for v in values {
        match list.last_mut() {
            Some((n, last)) if *last == v => *n += 1,
            _ => list.push((1, v)),
        }
    }
    let mut out = vec![0, list.len() as u32];
    list.iter().for_each(|(n, v)| out.extend([*n, *v]));
    words(&out)
}

fn write_mp4(tracks: &[Track]) -> Vec<u8> {
    let ftyp = boxed(b"ftyp", &[b"isom", &words(&[0x200]), b"isomiso2avc1mp41"]);
    // 映像と音声を、時刻の順に混ぜて並べる
    let mut order: Vec<(i64, usize, usize)> = Vec::new();
    for (t, track) in tracks.iter().enumerate() {
        let at = |s: &Sample| s.dts * i64::from(CLOCK) / i64::from(track.timescale);
        order.extend(track.samples.iter().enumerate().map(|(i, s)| (at(s), t, i)));
    }
    order.sort_unstable();
    let mut mdat = Vec::new();
    let mut offsets: Vec<Vec<u32>> = tracks.iter().map(|t| vec![0; t.samples.len()]).collect();
    for (_, t, i) in order {
        offsets[t][i] = (ftyp.len() + 8 + mdat.len()) as u32;
        mdat.extend_from_slice(&tracks[t].samples[i].data);
    }

    let zero = tracks.iter().map(Track::starts_at).min().unwrap_or(0);
    let mut longest = 0;
    let mut traks = Vec::new();
    for (i, (track, offsets)) in tracks.iter().zip(&offsets).enumerate() {
        let shown = track.duration() * i64::from(CLOCK) / i64::from(track.timescale);
        let wait = track.starts_at() - zero;
        longest = longest.max(wait + shown);
        traks.extend(trak(
            i as u32 + 1,
            track,
            offsets,
            wait as u32,
            shown as u32,
        ));
    }
    let mut mvhd = vec![0, 0, 0, CLOCK, longest as u32, 0x10000, 0x100_0000, 0, 0];
    mvhd.extend(MATRIX);
    mvhd.extend([0; 6]);
    mvhd.push(tracks.len() as u32 + 1);
    let moov = boxed(b"moov", &[&boxed(b"mvhd", &[&words(&mvhd)]), &traks]);
    [ftyp, boxed(b"mdat", &[&mdat]), moov].concat()
}

/// `wait`：全体の頭から、このトラックが始まるまで。`shown`：長さ。どちらも `CLOCK` の単位
fn trak(id: u32, track: &Track, offsets: &[u32], wait: u32, shown: u32) -> Vec<u8> {
    let video = track.is_video();
    let samples = &track.samples;
    let mut tkhd = vec![3, 0, 0, id, 0, wait + shown, 0, 0, 0];
    tkhd.push(if video { 0 } else { 0x100_0000 });
    tkhd.extend(MATRIX);
    tkhd.extend([u32::from(track.size.0) << 16, u32::from(track.size.1) << 16]);

    let first = samples[0].shift as u32;
    let mut edits = vec![0, 1, shown, first, 0x10000];
    if wait > 0 {
        edits.splice(1..2, [2, wait, u32::MAX, 0x10000]);
    }
    let mdhd = [
        0,
        0,
        0,
        track.timescale,
        track.duration() as u32,
        0x55c4_0000,
    ];
    let (kind, media): (&[u8; 4], _) = if video {
        (b"vide", boxed(b"vmhd", &[&words(&[1, 0, 0])]))
    } else {
        (b"soun", boxed(b"smhd", &[&words(&[0, 0])]))
    };
    let hdlr = boxed(b"hdlr", &[&words(&[0, 0]), kind, &[0; 13]]);
    let url = boxed(b"url ", &[&words(&[1])]);
    let dinf = boxed(b"dinf", &[&boxed(b"dref", &[&words(&[0, 1]), &url])]);

    let deltas = samples.windows(2).map(|w| w[1].dts - w[0].dts);
    let counted = |list: &[u32]| words(&[&[0, list.len() as u32], list].concat());
    let mut stbl = boxed(b"stsd", &[&words(&[0, 1]), &track.entry]);
    stbl.extend(boxed(
        b"stts",
        &[&runs(deltas.chain([track.tail]).map(|d| d as u32))],
    ));
    if samples.iter().any(|s| s.shift != 0) {
        stbl.extend(boxed(
            b"ctts",
            &[&runs(samples.iter().map(|s| s.shift as u32))],
        ));
    }
    if video {
        let keys = samples.iter().zip(1u32..).filter(|(s, _)| s.key);
        stbl.extend(boxed(
            b"stss",
            &[&counted(&keys.map(|(_, n)| n).collect::<Vec<_>>())],
        ));
    }
    stbl.extend(boxed(b"stsc", &[&words(&[0, 1, 1, 1, 1])]));
    let sizes: Vec<u32> = samples.iter().map(|s| s.data.len() as u32).collect();
    stbl.extend(boxed(b"stsz", &[&words(&[0]), &counted(&sizes)]));
    stbl.extend(boxed(b"stco", &[&counted(offsets)]));

    let minf = boxed(b"minf", &[&media, &dinf, &boxed(b"stbl", &[&stbl])]);
    let mdia = boxed(b"mdia", &[&boxed(b"mdhd", &[&words(&mdhd)]), &hdlr, &minf]);
    let edts = boxed(b"edts", &[&boxed(b"elst", &[&words(&edits)])]);
    boxed(b"trak", &[&boxed(b"tkhd", &[&words(&tkhd)]), &edts, &mdia])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1 秒の映像（64x64、H.264、10 コマ、B フレームあり）と音声（AAC、48 kHz）
    const TS: &[u8] = include_bytes!("../../tests/data/tiny.ts");

    fn find<'a>(data: &'a [u8], name: &[u8; 4]) -> Vec<&'a [u8]> {
        let at = data.windows(4).enumerate().filter(|(_, w)| w == name);
        at.map(|(i, _)| {
            let len = u32::from_be_bytes(data[i - 4..i].try_into().unwrap());
            &data[i + 4..i - 4 + len as usize]
        })
        .collect()
    }

    #[test]
    fn repacks_video_and_audio() {
        let out = ts_to_mp4(TS).unwrap();
        assert_eq!(&out[4..8], b"ftyp");
        let moov = find(&out, b"moov")[0];
        let sizes = find(moov, b"stsz");
        assert_eq!(sizes[0][8..12], 10u32.to_be_bytes());
        assert_eq!(sizes.len(), 2);
        assert_eq!(find(moov, b"avc1")[0][24..28], [0, 64, 0, 64]);
        assert_eq!(find(moov, b"mp4a").len(), 1);
        // 表の指す場所に、コマの長さが書いてある
        let first = u32::from_be_bytes(find(moov, b"stco")[0][8..12].try_into().unwrap()) as usize;
        let size = u32::from_be_bytes(sizes[0][12..16].try_into().unwrap());
        let nal = u32::from_be_bytes(out[first..first + 4].try_into().unwrap());
        assert!(nal + 4 <= size);
        // どの箱も、中身で終わりまで埋まっている
        let mut at = 0;
        while at < out.len() {
            at += u32::from_be_bytes(out[at..at + 4].try_into().unwrap()) as usize;
        }
        assert_eq!(at, out.len());
    }

    #[test]
    fn broken_input_is_an_error_and_never_panics() {
        assert!(ts_to_mp4(b"").is_err());
        assert!(ts_to_mp4(&[0; PACKET]).is_err());
        for cut in (0..TS.len()).step_by(97) {
            let _ = ts_to_mp4(&TS[..cut]);
        }
        for at in (0..TS.len()).step_by(13) {
            let mut bad = TS.to_vec();
            bad[at] ^= 0xff;
            let _ = ts_to_mp4(&bad);
        }
    }
}
