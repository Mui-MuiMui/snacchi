// @vitest-environment-options {"url":"https://accounts.google.com/signin"}
import { expect, it } from "vitest";
import { install as bluesky } from "../bluesky/index";
import { install as chiact } from "../chiact/index";
import { install as crepu } from "../crepu/index";
import { install as misskeyIo } from "../misskey_io/index";
import { install as mixi2 } from "../mixi2/index";
import { install as pommu } from "../pommu/index";
import { install as threads } from "../threads/index";
import { install as web } from "../web/index";
import { install as x } from "../x/index";

it("サイトの外のページ（ログイン画面など）では、通信の応答を読まない", () => {
  const w = window as unknown as { __snacchi?: unknown };
  const { open } = XMLHttpRequest.prototype;
  const { fetch } = window;
  for (const install of [x, bluesky, pommu, chiact, mixi2, crepu, misskeyIo, threads, web]) {
    delete w.__snacchi;
    install(window);
    expect(w.__snacchi).toBeDefined();
    expect(XMLHttpRequest.prototype.open).toBe(open);
    expect(window.fetch).toBe(fetch);
  }
});
