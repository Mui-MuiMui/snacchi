package app.snacchi.site

import app.snacchi.workspace.SiteId

/**
 * スマホ用の画面のまま出すサイトの、ページの幅の上限（CSS の px）。これより広いと、サイトがメニューを下から左に移す。
 * 決めていないサイトは null
 */
val SiteId.phoneWidth: Int?
    get() = when (this) {
        SiteId.X -> 499
        SiteId.Chiact -> 599
        else -> null
    }

/**
 * `screen` の大きさとして、端末の画面ではなくカラムの大きさを答える。X は、画面の幅と高さがどちらも 500 以上だと、
 * カラムがどんなに狭くても左側にメニューを出す。閉じた画面のように、もともと当てはまらないときは変えない。
 * ページのスクリプトより先に入れる
 */
val COLUMN_AS_SCREEN = """
(() => {
  if (window.top !== window) return;
  const max = ${SiteId.X.phoneWidth};
  const real = (name) => Object.getOwnPropertyDescriptor(Screen.prototype, name).get;
  const width = real('width'), height = real('height');
  const answer = (name, column) => {
    const own = real(name);
    Object.defineProperty(Screen.prototype, name, {
      configurable: true, enumerable: true,
      get() { return Math.min(width.call(this), height.call(this)) > max ? column(own.call(this)) : own.call(this); },
    });
  };
  for (const name of ['width', 'availWidth']) answer(name, (own) => Math.min(window.outerWidth || own, max));
  for (const name of ['height', 'availHeight']) answer(name, (own) => Math.min(window.outerHeight || own, own));
})()
""".trimIndent()
