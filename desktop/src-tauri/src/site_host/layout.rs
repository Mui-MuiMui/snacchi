//! 枠の UI が測ったカラムの位置を、サイト用 WebView の置き場所に変える（architecture.md §2.2.1）。純粋な計算だけ。
//!
//! UI は CSS ピクセル（枠の WebView の左上が原点）で、見える範囲とカラム本体の枠を報告する。
//! サイト用の WebView は「見える範囲」の子ウィンドウの中の「帯」の子ウィンドウに載せるので、
//! カラムの置き場所は、カラムが並ぶ範囲の左上を原点にした帯の中の座標にする。
//! 横スクロールで変わるのは帯の位置だけで、カラムごとの置き場所は変わらない。
//!
//! 見える範囲の子ウィンドウは枠の UI の上に重なる（airspace）。カラムのない場所まで覆わないように、
//! 見える範囲のうち、カラムが並ぶ範囲と重なる部分だけにする。

use crate::ipc::{LayoutReport, Rect};
use crate::workspace::ColumnId;

/// 物理ピクセルの矩形（`RECT` と同じ向き）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PxRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PxRect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
    pub fn is_empty(&self) -> bool {
        self.width() <= 0 || self.height() <= 0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColumnPlacement {
    pub id: ColumnId,
    /// 帯の中の座標
    pub bounds: PxRect,
    /// 見える範囲と重なっているか
    pub visible: bool,
}

/// サイトの WebView を切り抜く場所。見える範囲の子ウィンドウの中の座標
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PxCutout {
    pub rect: PxRect,
    pub radius: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    /// 見える範囲の子ウィンドウ。枠のウィンドウのクライアント座標。覆うものがなければ空
    pub window: PxRect,
    /// 帯の左上。見える範囲の子ウィンドウの中の座標（横スクロールの分だけ負になる）
    pub strip_pos: (i32, i32),
    /// 帯の大きさ（幅、高さ）
    pub strip_size: (i32, i32),
    pub columns: Vec<ColumnPlacement>,
    pub cutouts: Vec<PxCutout>,
}

impl Placement {
    pub fn column(&self, id: &ColumnId) -> Option<&ColumnPlacement> {
        self.columns.iter().find(|c| &c.id == id)
    }
}

fn px(v: f64, scale: f64) -> i32 {
    (v * scale).round() as i32
}

fn px_rect(left: f64, top: f64, right: f64, bottom: f64, scale: f64) -> PxRect {
    PxRect {
        left: px(left, scale),
        top: px(top, scale),
        right: px(right, scale),
        bottom: px(bottom, scale),
    }
}

fn overlaps(a: &Rect, b: &Rect) -> bool {
    a.width > 0.0
        && a.height > 0.0
        && a.x < b.x + b.width
        && a.x + a.width > b.x
        && a.y < b.y + b.height
        && a.y + a.height > b.y
}

/// `scale` は CSS ピクセルから物理ピクセルへの倍率（ウィンドウの DPI / 96）。
/// 隣り合うカラムの境目が丸めでずれないように、幅ではなく左右の端をそれぞれ丸める
pub fn place(report: &LayoutReport, scale: f64) -> Placement {
    let vp = &report.viewport;
    let rects: Vec<&Rect> = report
        .rects
        .iter()
        .map(|c| &c.rect)
        .filter(|r| r.width > 0.0 && r.height > 0.0)
        .collect();
    let Some(first) = rects.first() else {
        return Placement {
            window: PxRect::default(),
            strip_pos: (0, 0),
            strip_size: (0, 0),
            columns: report
                .rects
                .iter()
                .map(|c| ColumnPlacement {
                    id: c.column.clone(),
                    bounds: PxRect::default(),
                    visible: false,
                })
                .collect(),
            cutouts: vec![],
        };
    };

    // カラムが並ぶ範囲。原点は左上
    let origin_x = rects.iter().map(|r| r.x).fold(first.x, f64::min);
    let origin_y = rects.iter().map(|r| r.y).fold(first.y, f64::min);
    let extent_right = rects.iter().map(|r| r.x + r.width).fold(f64::MIN, f64::max);
    let extent_bottom = rects
        .iter()
        .map(|r| r.y + r.height)
        .fold(f64::MIN, f64::max);

    // 見える範囲のうち、カラムが並ぶ範囲と重なる部分
    let (wl, wt) = (vp.x.max(origin_x), vp.y.max(origin_y));
    let (wr, wb) = (
        (vp.x + vp.width).min(extent_right),
        (vp.y + vp.height).min(extent_bottom),
    );
    let window = if wr > wl && wb > wt {
        px_rect(wl, wt, wr, wb, scale)
    } else {
        PxRect::default()
    };

    let columns: Vec<ColumnPlacement> = report
        .rects
        .iter()
        .map(|c| {
            let r = &c.rect;
            ColumnPlacement {
                id: c.column.clone(),
                bounds: px_rect(
                    r.x - origin_x,
                    r.y - origin_y,
                    r.x + r.width - origin_x,
                    r.y + r.height - origin_y,
                    scale,
                ),
                visible: overlaps(r, vp),
            }
        })
        .collect();
    let strip_size = (
        columns.iter().map(|c| c.bounds.right).max().unwrap_or(0),
        columns.iter().map(|c| c.bounds.bottom).max().unwrap_or(0),
    );
    let cutouts = report
        .cutouts
        .iter()
        .map(|c| {
            let r = px_rect(
                c.rect.x,
                c.rect.y,
                c.rect.x + c.rect.width,
                c.rect.y + c.rect.height,
                scale,
            );
            PxCutout {
                rect: PxRect {
                    left: r.left - window.left,
                    top: r.top - window.top,
                    right: r.right - window.left,
                    bottom: r.bottom - window.top,
                },
                radius: px(c.radius, scale),
            }
        })
        .collect();
    Placement {
        strip_pos: (
            px(origin_x, scale) - window.left,
            px(origin_y, scale) - window.top,
        ),
        window,
        strip_size,
        columns,
        cutouts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::{ColumnRect, Cutout};

    fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    /// 左に 200 のサイドバー、上に 100 のヘッダー。カラムは隙間なしで並ぶ
    fn report(scroll: f64, widths: &[f64]) -> LayoutReport {
        let mut x = 200.0 - scroll;
        let rects = widths
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let r = ColumnRect {
                    column: ColumnId(format!("c{i}")),
                    rect: rect(x, 100.0, *w, 600.0),
                };
                x += w;
                r
            })
            .collect();
        LayoutReport {
            rects,
            viewport: rect(200.0, 60.0, 800.0, 700.0),
            cutouts: vec![],
        }
    }

    fn visible(p: &Placement) -> Vec<bool> {
        p.columns.iter().map(|c| c.visible).collect()
    }

    #[test]
    fn scrolling_moves_only_the_strip() {
        let widths = [400.0; 4];
        let a = place(&report(0.0, &widths), 1.0);
        let b = place(&report(250.0, &widths), 1.0);
        for (x, y) in a.columns.iter().zip(&b.columns) {
            assert_eq!(
                x.bounds, y.bounds,
                "カラムの置き場所は横スクロールで変わらない"
            );
        }
        assert_eq!((a.strip_pos.0, b.strip_pos.0), (0, -250));
        assert_eq!(a.window, b.window);
    }

    #[test]
    fn visibility_follows_the_viewport() {
        let widths = [400.0; 4];
        assert_eq!(
            visible(&place(&report(0.0, &widths), 1.0)),
            [true, true, false, false]
        );
        // 250 スクロール：c0 は 150 だけ残る、c3 は 1000 から始まるので外
        assert_eq!(
            visible(&place(&report(250.0, &widths), 1.0)),
            [true, true, true, false]
        );
        // 端がちょうど接するだけなら見えていない
        assert_eq!(
            visible(&place(&report(400.0, &widths), 1.0)),
            [false, true, true, false]
        );
    }

    #[test]
    fn columns_are_placed_relative_to_the_top_left_of_the_row() {
        let p = place(&report(0.0, &[300.0, 500.0]), 1.0);
        assert_eq!(
            p.columns[0].bounds,
            PxRect {
                left: 0,
                top: 0,
                right: 300,
                bottom: 600
            }
        );
        assert_eq!(
            p.columns[1].bounds,
            PxRect {
                left: 300,
                top: 0,
                right: 800,
                bottom: 600
            }
        );
        assert_eq!(p.strip_size, (800, 600));
    }

    #[test]
    fn the_window_covers_only_where_columns_are() {
        // 幅 800 の見える範囲に、300 + 200 のカラムだけ。縦はカラムの範囲（100〜700）に切り詰める
        let p = place(&report(0.0, &[300.0, 200.0]), 1.0);
        assert_eq!(
            p.window,
            PxRect {
                left: 200,
                top: 100,
                right: 700,
                bottom: 700
            }
        );
        assert_eq!(p.strip_pos, (0, 0));

        // 左へ 100 スクロールして、最初のカラムの左が見える範囲からはみ出したとき
        let p = place(&report(100.0, &[600.0, 600.0]), 1.0);
        assert_eq!(
            p.window,
            PxRect {
                left: 200,
                top: 100,
                right: 1000,
                bottom: 700
            }
        );
        assert_eq!(p.strip_pos, (-100, 0));
    }

    #[test]
    fn rounding_keeps_neighbours_touching_at_fractional_scales() {
        for scale in [1.25, 1.5, 1.75, 2.0] {
            let p = place(&report(33.3, &[333.3, 333.3, 333.4]), scale);
            for pair in p.columns.windows(2) {
                assert_eq!(pair[0].bounds.right, pair[1].bounds.left, "scale {scale}");
            }
        }
    }

    #[test]
    fn scale_converts_css_to_physical_pixels() {
        let p = place(&report(0.0, &[400.0]), 1.5);
        assert_eq!(
            p.window,
            PxRect {
                left: 300,
                top: 150,
                right: 900,
                bottom: 1050
            }
        );
        assert_eq!(
            p.columns[0].bounds,
            PxRect {
                left: 0,
                top: 0,
                right: 600,
                bottom: 900
            }
        );
    }

    #[test]
    fn cutouts_are_relative_to_the_window_and_scaled() {
        let mut r = report(0.0, &[400.0]);
        r.cutouts = vec![Cutout {
            rect: rect(300.0, 90.0, 200.0, 150.0),
            radius: 10.0,
        }];
        let p = place(&r, 1.5);
        // 見える範囲は (200, 100) から。上に 10 はみ出した分は負になる
        assert_eq!(
            p.cutouts,
            [PxCutout {
                rect: PxRect {
                    left: 150,
                    top: -15,
                    right: 450,
                    bottom: 210
                },
                radius: 15
            }]
        );
        assert!(p.columns[0].visible);
    }

    #[test]
    fn no_columns_means_no_window() {
        let p = place(
            &LayoutReport {
                rects: vec![],
                viewport: rect(200.0, 60.0, 800.0, 700.0),
                cutouts: vec![],
            },
            1.0,
        );
        assert!(p.columns.is_empty());
        assert!(p.window.is_empty());
    }

    #[test]
    fn a_collapsed_column_is_not_visible_and_does_not_make_a_window() {
        let mut r = report(0.0, &[400.0]);
        r.rects[0].rect.height = 0.0;
        let p = place(&r, 1.0);
        assert!(!p.columns[0].visible);
        assert!(p.window.is_empty());
    }
}
