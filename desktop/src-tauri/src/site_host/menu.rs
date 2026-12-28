//! 右クリックのメニューに足す項目（architecture.md §4.5）。純粋な組み立てだけ。

use crate::adapter_bridge::{MediaKind, PostRef};
use crate::lang::tr;
use crate::media::SaveSelection;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuAction {
    /// 正規化した投稿 URL をクリップボードへ
    CopyUrl(String),
    /// 「あとで見る」の一覧に入れる
    ReadLater,
    Save(SaveSelection),
    /// このサイトでは使えないことを示すだけ。灰色で出す
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    pub label: &'static str,
    pub action: MenuAction,
}

/// 標準メニューの先頭に足す項目。`hit` は右クリックした場所にあったメディアの index。
/// 使えないものは出さない（画像のない投稿に「画像を保存」は出ない）
pub fn items_for(post: &PostRef, hit: Option<usize>) -> Vec<MenuItem> {
    let of_kind = |kind: MediaKind| {
        post.media
            .iter()
            .filter(move |m| m.kind == kind)
            .map(|m| m.index)
            .collect::<Vec<_>>()
    };
    let images = of_kind(MediaKind::Image);
    let videos = of_kind(MediaKind::Video);

    let mut items: Vec<MenuItem> = post
        .url
        .iter()
        .map(|url| MenuItem {
            label: tr("snacchi: 投稿の URL をコピー", "snacchi: Copy post URL"),
            action: MenuAction::CopyUrl(url.to_string()),
        })
        .collect();
    if post.url.is_some() {
        items.push(MenuItem {
            label: tr("snacchi: あとで見る", "snacchi: Save for later"),
            action: MenuAction::ReadLater,
        });
    }
    // 1 枚だけの投稿なら、どこを右クリックしても「この画像」で迷わない
    let one_image = match (hit.filter(|i| images.contains(i)), images.as_slice()) {
        (Some(i), _) => Some(i),
        (None, [only]) => Some(*only),
        _ => None,
    };
    if let Some(i) = one_image {
        items.push(MenuItem {
            label: tr("snacchi: この画像を保存", "snacchi: Save this image"),
            action: MenuAction::Save(SaveSelection::One(i)),
        });
    }
    let unavailable = post.site.unavailable_saving();
    if images.len() >= 2 && unavailable.is_none() {
        items.push(MenuItem {
            label: tr("snacchi: すべての画像を保存", "snacchi: Save all images"),
            action: MenuAction::Save(SaveSelection::AllImages),
        });
    }
    if let Some(v) = hit
        .filter(|i| videos.contains(i))
        .or_else(|| videos.first().copied())
    {
        items.push(MenuItem {
            label: tr("snacchi: 動画を保存", "snacchi: Save video"),
            action: MenuAction::Save(SaveSelection::Video(v)),
        });
    }
    if let Some(label) = unavailable {
        items.push(MenuItem {
            label,
            action: MenuAction::Unavailable,
        });
    }
    items
}

/// `ContextMenuRequested` の `Location`（DIP）をページの CSS ピクセルに直す。
/// `ZoomFactor` だけで割る。表示倍率（RasterizationScale）では割らない。割ると倍率 150% で数十 px ずれる
pub fn css_point(location: (i32, i32), zoom: f64) -> (f64, f64) {
    let zoom = if zoom.is_finite() && zoom > 0.0 {
        zoom
    } else {
        1.0
    };
    (location.0 as f64 / zoom, location.1 as f64 / zoom)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapter_bridge::{parse_resolve, Resolved};
    use crate::workspace::SiteId;
    use serde_json::json;

    fn post(media: &[&str]) -> PostRef {
        let media: Vec<_> = media
            .iter()
            .enumerate()
            .map(|(i, kind)| match *kind {
                "image" => json!({"kind":"image","index":i,"mediaId":format!("m{i}"),
                    "url":format!("https://pbs.twimg.com/media/m{i}?format=jpg&name=orig"),"ext":"jpg"}),
                _ => json!({"kind":"video","index":i,"mediaId":null,
                    "url":"https://video.twimg.com/v.mp4","ext":"mp4"}),
            })
            .collect();
        let v = json!({"ok":true,"post":{"site":"x","postId":"1","account":"alice",
            "url":"https://x.com/alice/status/1","media":media},"hit":null});
        match parse_resolve(SiteId::X, &v.to_string()).unwrap() {
            Resolved::Found { post, .. } => post,
            r => panic!("{r:?}"),
        }
    }

    fn labels(items: &[MenuItem]) -> Vec<&'static str> {
        items.iter().map(|i| i.label).collect()
    }

    #[test]
    fn a_post_without_media_only_offers_the_url() {
        let items = items_for(&post(&[]), None);
        assert_eq!(
            labels(&items),
            ["snacchi: 投稿の URL をコピー", "snacchi: あとで見る"]
        );
        assert_eq!(
            items[0].action,
            MenuAction::CopyUrl("https://x.com/alice/status/1".into())
        );
    }

    #[test]
    fn a_site_that_saves_one_image_at_a_time_says_so() {
        let json = include_str!("../../../../adapters/fixtures/resolve/mixi2-image.json");
        let Ok(Resolved::Found { post, hit }) = parse_resolve(SiteId::Mixi2, json) else {
            panic!("fixture");
        };
        let actions = |hit| -> Vec<_> {
            items_for(&post, hit)
                .into_iter()
                .map(|i| i.action)
                .collect()
        };
        let copy = MenuAction::CopyUrl(post.url.as_ref().unwrap().to_string());
        let one = MenuAction::Save(SaveSelection::One(1));
        let later = MenuAction::ReadLater;
        assert_eq!(
            actions(hit),
            [copy.clone(), later.clone(), one, MenuAction::Unavailable]
        );
        assert_eq!(actions(None), [copy, later, MenuAction::Unavailable]);

        let json = include_str!("../../../../adapters/fixtures/resolve/mixi2-video.json");
        let Ok(Resolved::Found { post, hit }) = parse_resolve(SiteId::Mixi2, json) else {
            panic!("fixture");
        };
        let video = MenuAction::Save(SaveSelection::Video(0));
        assert!(items_for(&post, hit).iter().any(|i| i.action == video));
    }

    #[test]
    fn an_unknown_url_is_not_offered() {
        let json = include_str!("../../../../adapters/fixtures/resolve/crepu-no-url.json");
        let Ok(Resolved::Found { post, hit }) = parse_resolve(SiteId::Crepu, json) else {
            panic!("fixture");
        };
        let actions: Vec<_> = items_for(&post, hit)
            .into_iter()
            .map(|i| i.action)
            .collect();
        assert_eq!(actions, []);
    }

    #[test]
    fn a_single_image_is_always_this_image() {
        let p = post(&["image"]);
        for hit in [None, Some(0)] {
            let items = items_for(&p, hit);
            assert_eq!(items[2].action, MenuAction::Save(SaveSelection::One(0)));
            assert_eq!(items.len(), 3);
        }
    }

    #[test]
    fn several_images_offer_this_one_only_when_the_click_was_on_one() {
        let p = post(&["image", "image", "image"]);
        let on = items_for(&p, Some(1));
        assert_eq!(
            on.iter().map(|i| i.action.clone()).collect::<Vec<_>>(),
            [
                MenuAction::CopyUrl("https://x.com/alice/status/1".into()),
                MenuAction::ReadLater,
                MenuAction::Save(SaveSelection::One(1)),
                MenuAction::Save(SaveSelection::AllImages),
            ]
        );
        let off = items_for(&p, None);
        assert_eq!(off.len(), 3);
        assert_eq!(off[2].action, MenuAction::Save(SaveSelection::AllImages));
    }

    #[test]
    fn video_is_offered_for_the_clicked_or_first_video() {
        let p = post(&["image", "video", "video"]);
        assert!(items_for(&p, Some(2))
            .iter()
            .any(|i| i.action == MenuAction::Save(SaveSelection::Video(2))));
        assert!(items_for(&p, None)
            .iter()
            .any(|i| i.action == MenuAction::Save(SaveSelection::Video(1))));
        // 画像の上を右クリックしたときも、動画の項目は出る
        assert!(items_for(&p, Some(0))
            .iter()
            .any(|i| i.action == MenuAction::Save(SaveSelection::Video(1))));
    }

    #[test]
    fn css_point_divides_by_zoom_only() {
        assert_eq!(css_point((300, 150), 1.0), (300.0, 150.0));
        assert_eq!(css_point((300, 150), 1.5), (200.0, 100.0));
        assert_eq!(css_point((300, 150), 0.0), (300.0, 150.0));
        assert_eq!(css_point((300, 150), f64::NAN), (300.0, 150.0));
    }
}
