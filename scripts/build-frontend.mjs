import { spawn } from "node:child_process";
import { mkdirSync, rmSync, statSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";

if (process.env.ST_SKIP_FRONTEND) {
  process.exit(0);
}

const root = new URL("..", import.meta.url).pathname;
mkdirSync(`${root}target`, { recursive: true });
const lock = `${root}target/frontend.lock`;

let held = false;
for (let i = 0; i < 600; i++) {
  try {
    mkdirSync(lock);
    held = true;
    break;
  } catch {
    try {
      if (Date.now() - statSync(lock).mtimeMs > 120_000) {
        rmSync(lock, { recursive: true, force: true });
      }
    } catch {}
    await sleep(500);
  }
}
if (!held) {
  console.error("frontend build lock timeout");
  process.exit(1);
}

const code = await new Promise((resolve) => {
  const child = spawn("npm", ["run", "build"], {
    stdio: "inherit",
    shell: process.platform === "win32",
  });
  child.on("exit", (c) => resolve(c ?? 1));
});
rmSync(lock, { recursive: true, force: true });
process.exit(code);
