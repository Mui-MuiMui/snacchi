// 見本の「あとで見る」。名前もタグも作りもの。タグの変え方の本物は `read_later/tags.rs`
import type { LaterList } from "../bindings/LaterList";
import type { LaterPost } from "../bindings/LaterPost";
import type { LaterTag } from "../bindings/LaterTag";
import type { TagColor } from "../bindings/TagColor";
import type { TagEdit } from "../bindings/TagEdit";
import { tr } from "../lang";
import { tagName } from "../laterFilter";

/** `?tags=many` で足すタグ */
const MANY: [string, string][] = [
  ["料理", "Recipes"], ["旅行の下調べ", "Trip planning"], ["あとで返信", "Reply later"], ["参考にする構図", "Composition ideas"], ["音楽", "Music"], ["ゲーム", "Games"],
  ["本", "Books"], ["映画", "Films"], ["道具", "Tools"], ["写真", "Photos"], ["締め切りがあるもの", "Has a deadline"], ["通販", "Shopping"], ["勉強会", "Meetups"], ["手芸", "Crafts"],
];
const COLORS: (TagColor | null)[] = [null, "orange", "green", "teal", "purple", "pink", "yellow", "red", "blue"];

export function mockReadLater(params: URLSearchParams, thumb: (ink: string, paper: string) => string, changed: (list: LaterList) => void) {
  let tags: (LaterTag & { used: number })[] = [
    { id: "tag:event", name: tr("イベント", "Events"), color: "red", used: 30 },
    { id: "tag:art", name: tr("お絵かき", "Drawing"), color: "blue", used: 20 },
    { id: "tag:read", name: tr("あとで読む", "To read"), color: null, used: 10 },
  ];
  if (params.get("tags") === "many") tags.push(...MANY.map(([ja, en], i) => ({ id: `tag:many${i}`, name: tr(ja, en), color: COLORS[i % COLORS.length]!, used: 9 - i / 100 })));
  if (params.get("tags") === "none") tags = [];

  let posts: LaterPost[] = [
    { site: "x", url: "https://x.com/sample/status/100", account: "sample", name: tr("サンプル太郎", "Sample Taro"), text: tr("来月のイベントのお知らせです。会場の地図と、当日の時間割をまとめました。入場は 10 時からで、午前中は整理券を配ります", "Next month’s event: here are the venue map and the schedule for the day. Doors open at 10, and you’ll need a numbered ticket in the morning"), thumb: thumb("#7aa7d9", "#dfe9f5"), saved_at: 1798340000, tags: ["tag:event"] },
    { site: "bluesky", url: "https://bsky.app/profile/sample.example.com/post/3n5j4wsbv622a", account: "sample.example.com", name: tr("見本の色えんぴつ", "Pencil Sample"), text: tr("色えんぴつの塗り方を 5 つの手順で書きました", "How I color with pencils, in five steps"), thumb: null, saved_at: 1798250000, tags: ["tag:art", "tag:read"] },
    { site: "pommu", url: "https://ch.dlsite.com/pommu/posts/abc", account: "sample_art", name: null, text: null, thumb: thumb("#d99a7a", "#f7e6dc"), saved_at: 1798160000, tags: [] },
    { site: "crepu", url: "https://crepu.net/post/100", account: "sample_circle", name: tr("見本サークル", "Sample Circle"), text: tr("新刊のサンプルを公開しました", "Preview pages of my new book are up"), thumb: null, saved_at: 1798000000, tags: ["tag:event"] },
  ];
  // 多く入れたときの見本（?later=1000）
  const extra = Number(params.get("later") ?? 0);
  for (let i = 0; i < extra; i++) posts.push({ ...posts[i % 4]!, url: `${posts[i % 4]!.url}${i}`, saved_at: 1797900000 - i * 3600 });

  let manual = false;
  let order: string[] = [];
  let clock = 100;
  const list = (): LaterList => {
    const place = (id: string) => (manual && order.includes(id) ? order.indexOf(id) : order.length);
    const sorted = [...tags].sort((a, b) => place(a.id) - place(b.id) || b.used - a.used);
    return { posts, manual, tags: sorted.map(({ used: _, ...t }) => t) };
  };
  const retag = (url: string, f: (ids: string[]) => string[]) => {
    posts = posts.map((p) => (p.url === url ? { ...p, tags: f(p.tags) } : p));
  };
  const attach = (url: string, id: string) => {
    retag(url, (ids) => [...ids.filter((x) => x !== id), id]);
    tags = tags.map((t) => (t.id === id ? { ...t, used: ++clock } : t));
  };
  const update = (id: string, next: Partial<LaterTag>) => {
    tags = tags.map((t) => (t.id === id ? { ...t, ...next } : t));
  };

  return {
    list,
    remove: (url: string) => {
      posts = posts.filter((p) => p.url !== url);
      changed(list());
    },
    edit: (e: TagEdit) => {
      switch (e.type) {
        case "attach": attach(e.url, e.id); break;
        case "detach": retag(e.url, (ids) => ids.filter((x) => x !== e.id)); break;
        case "create": {
          const name = tagName(e.name);
          let tag = tags.find((t) => t.name === name);
          if (!tag) tags.push((tag = { id: `tag:new${++clock}`, name, color: null, used: clock }));
          if (e.post) attach(e.post, tag.id);
          break;
        }
        case "rename": update(e.id, { name: e.name }); break;
        case "set_color": update(e.id, { color: e.color }); break;
        case "remove":
          tags = tags.filter((t) => t.id !== e.id);
          posts = posts.map((p) => ({ ...p, tags: p.tags.filter((x) => x !== e.id) }));
          break;
        case "set_sort":
          if (e.manual && order.length === 0) order = e.shown;
          manual = e.manual;
          break;
        case "reorder": order = e.order; break;
      }
      changed(list());
    },
  };
}
