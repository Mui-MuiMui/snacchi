// CI（.github/workflows/ci.yml）と同じ検査を手元で回す。使い方：pnpm check
// 互いに待たなくてよいものは同時に走らせる。失敗したものだけ出力を見せる
import { spawn } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
let failed = false;

function run(command, cwd = ".", env = {}) {
  const started = Date.now();
  return new Promise((done) => {
    const p = spawn(command, { cwd: new URL(`${cwd}/`, `file:///${root.replaceAll("\\", "/")}`), shell: true, env: { ...process.env, ...env } });
    let out = "";
    p.stdout.on("data", (d) => (out += d));
    p.stderr.on("data", (d) => (out += d));
    p.on("close", (code) => {
      console.log(`${code === 0 ? "ok  " : "FAIL"} ${command}（${Math.round((Date.now() - started) / 1000)} 秒）`);
      if (code !== 0) {
        failed = true;
        console.log(out);
      }
      done();
    });
  });
}

const rust = "desktop/src-tauri";
await Promise.all([run("node scripts/wording/check.mjs"), run("node scripts/wording/pairs.mjs")]);
// adapters/dist と desktop/dist は Rust が読むので、先に作る
await run("pnpm --filter @snacchi/adapters build");
await Promise.all([
  run("pnpm --filter @snacchi/adapters test"),
  run("pnpm --filter @snacchi/adapters typecheck"),
  run("pnpm --filter @snacchi/desktop build"),
  run("pnpm --filter @snacchi/desktop test"),
  run("cargo fmt --check", rust),
]);
if (!failed) {
  await run("cargo clippy --all-targets -- -D warnings", rust);
  await run("cargo test", rust);
  await run("git diff --exit-code -- desktop/src/bindings");
}
// Android は、SDK の場所（android/local.properties）が書いてある PC でだけ回す
const local = new URL("../android/local.properties", import.meta.url);
if (!failed && existsSync(local)) {
  const home = /^gradle\.user\.home=(.+)$/m.exec(readFileSync(local, "utf8"))?.[1].trim().replaceAll("\\\\", "\\").replaceAll("\\:", ":");
  await run(process.platform === "win32" ? ".\\gradlew.bat --console=plain :app:testDebugUnitTest :app:lintDebug" : "./gradlew --console=plain :app:testDebugUnitTest :app:lintDebug", "android", home ? { GRADLE_USER_HOME: home } : {});
} else if (!existsSync(local)) {
  console.log("--   Android（android/local.properties がないので飛ばす）");
}
process.exit(failed ? 1 : 0);
