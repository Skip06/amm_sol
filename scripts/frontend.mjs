import { createServer } from "node:http";
import { createRequire } from "node:module";
import { copyFile, cp, mkdir, readFile, realpath } from "node:fs/promises";
import { extname, dirname, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const app = fileURLToPath(new URL("../app/", import.meta.url));
const client = resolve(
  dirname(require.resolve("@solana/web3.js")),
  "index.iife.min.js"
);
const types = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".svg": "image/svg+xml",
  ".webp": "image/webp",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".avif": "image/avif",
  ".woff2": "font/woff2",
  ".otf": "font/otf",
};

if (process.argv[2] === "build") {
  const output = fileURLToPath(new URL("../dist/", import.meta.url));
  await mkdir(output, { recursive: true });
  await cp(app, output, {
    recursive: true,
    filter: (file) => !/\.(?:test\.js|md|json)$/.test(file),
  });
  await copyFile(client, resolve(output, "solana-web3.js"));
  await copyFile(
    resolve(dirname(client), "../LICENSE"),
    resolve(output, "solana-web3-LICENSE.txt")
  );
  console.log(`Frontend built in ${output}`);
} else {
  const root = await realpath(app);
  const port = Number(process.env.PORT ?? 5173);
  createServer(async (request, response) => {
    try {
      const pathname = decodeURIComponent(
        new URL(request.url, "http://127.0.0.1").pathname
      );
      const path = pathname === "/" ? "/index.html" : pathname;
      const type = types[extname(path)];
      if (!type || path.endsWith(".test.js")) throw new Error("File not found");
      const isClient = path === "/solana-web3.js";
      const file = isClient
        ? client
        : await realpath(resolve(root, "." + path));
      if (!isClient && !file.startsWith(root + sep)) {
        throw new Error("File not found");
      }
      const body = await readFile(file);
      response.writeHead(200, {
        "Content-Type": type,
        "X-Content-Type-Options": "nosniff",
        "Cache-Control": "no-cache",
      });
      response.end(body);
    } catch {
      response.writeHead(404, { "Content-Type": "text/plain; charset=utf-8" });
      response.end("File not found");
    }
  }).listen(port, "127.0.0.1", () => {
    console.log(`Current AMM is available at http://127.0.0.1:${port}/`);
  });
}
