import { mkdir, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";

const out = resolve("src-tauri/icons/icon.ico");
await mkdir(dirname(out), { recursive: true });

// A small 32x32, 32-bit BGRA icon (DIB) with a purple Motion Engine mark.
const width = 32, height = 32, pixelBytes = width * height * 4;
const dib = Buffer.alloc(40 + pixelBytes + height * 4);
dib.writeUInt32LE(40, 0);
dib.writeInt32LE(width, 4);
dib.writeInt32LE(height * 2, 8);
dib.writeUInt16LE(1, 12);
dib.writeUInt16LE(32, 14);
dib.writeUInt32LE(pixelBytes, 20);
let offset = 40;
for (let y = height - 1; y >= 0; y--) {
  for (let x = 0; x < width; x++) {
    const dx = x - 15.5, dy = y - 15.5;
    const rounded = dx * dx + dy * dy < 225;
    const mark = (x >= 9 && x <= 22 && y >= 7 && y <= 24 &&
      (x <= 12 || x >= 19 || y <= 10 || y >= 21));
    const color = mark ? [245, 244, 255, 255] : rounded ? [126, 105, 238, 255] : [0, 0, 0, 0];
    dib[offset++] = color[2]; dib[offset++] = color[1];
    dib[offset++] = color[0]; dib[offset++] = color[3];
  }
}
const maskOffset = 40 + pixelBytes;
const ico = Buffer.alloc(6 + 16 + dib.length);
ico.writeUInt16LE(0, 0); ico.writeUInt16LE(1, 2); ico.writeUInt16LE(1, 4);
ico[6] = 32; ico[7] = 32; ico[8] = 0; ico[9] = 0;
ico.writeUInt16LE(1, 10); ico.writeUInt16LE(32, 12);
ico.writeUInt32LE(dib.length, 14); ico.writeUInt32LE(22, 18);
dib.copy(ico, 22);
await writeFile(out, ico);
console.log(`Generated ${out}`);
