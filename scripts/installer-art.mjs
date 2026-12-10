// Draws the installer's two pictures from the app's logo, colours and font.
// NSIS only takes bitmaps of a fixed size. Run: node scripts/installer-art.mjs
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { chromium } from "@playwright/test";

const font = (weight) => {
  const data = readFileSync(`src/assets/fonts/poppins-${weight}.woff2`).toString("base64");
  return `@font-face { font-family: Poppins; font-weight: ${weight}; src: url(data:font/woff2;base64,${data}); }`;
};
const logo = `data:image/svg+xml;base64,${readFileSync("assets/logo.svg").toString("base64")}`;

/** Runs in the page, so it can only use what is passed to it. */
async function render({ name, logo, scale }) {
  const art = {
    // The strip down the side of the welcome and finish pages.
    sidebar: [164, 314, (c, mark) => {
      c.fillStyle = "#231a4a";
      c.fillRect(0, 0, 164, 314);

      // A burrow like the ones on the map, running off the bottom edge.
      c.strokeStyle = "#4b4175";
      c.lineWidth = 5;
      c.lineCap = "round";
      const tunnel = (x1, y1, x2, y2) => {
        c.beginPath();
        c.moveTo(x1, y1);
        c.lineTo(x2, y2);
        c.stroke();
      };
      tunnel(38, 258, 118, 222);
      tunnel(38, 258, 128, 288);
      tunnel(118, 222, 180, 250);
      const room = (x, y, r, colour) => {
        c.fillStyle = colour;
        c.beginPath();
        c.arc(x, y, r, 0, Math.PI * 2);
        c.fill();
      };
      room(38, 258, 19, "#a9d86e");
      room(118, 222, 13, "#d6456b");
      room(128, 288, 9, "#fbf6ea");

      c.drawImage(mark, 52, 34, 60, 60);
      // The logo is ink on ink here, so it gets a ring to stand out.
      c.strokeStyle = "#e6def5";
      c.lineWidth = 2;
      c.beginPath();
      c.roundRect(51, 33, 62, 62, 13);
      c.stroke();

      c.textAlign = "center";
      c.fillStyle = "#fbf6ea";
      c.font = "700 30px Poppins";
      c.fillText("warren", 82, 132);
      c.fillStyle = "#e6def5";
      c.font = "400 11px Poppins";
      c.fillText("All your repos,", 82, 156);
      c.fillText("one home.", 82, 172);
    }],
    // The corner of every other page, on the installer's own white.
    header: [150, 57, (c, mark) => {
      c.fillStyle = "#ffffff";
      c.fillRect(0, 0, 150, 57);
      c.drawImage(mark, 16, 10, 36, 36);
      c.fillStyle = "#231a4a";
      c.font = "700 22px Poppins";
      c.textBaseline = "middle";
      c.fillText("warren", 60, 30);
    }],
  };

  const mark = new Image();
  mark.src = logo;
  await mark.decode();
  const [width, height, draw] = art[name];
  const big = Object.assign(document.createElement("canvas"), { width: width * scale, height: height * scale });
  const context = big.getContext("2d");
  context.scale(scale, scale);
  draw(context, mark);
  const small = Object.assign(document.createElement("canvas"), { width, height });
  const out = small.getContext("2d");
  out.imageSmoothingQuality = "high";
  out.drawImage(big, 0, 0, width, height);
  return {
    width,
    height,
    pixels: Array.from(out.getImageData(0, 0, width, height).data),
    preview: big.toDataURL("image/png"),
  };
}

/** 24-bit bitmap, bottom row first, rows padded to four bytes. */
function bitmap(width, height, rgba) {
  const row = Math.ceil((width * 3) / 4) * 4;
  const file = Buffer.alloc(54 + row * height);
  file.write("BM");
  file.writeUInt32LE(file.length, 2);
  file.writeUInt32LE(54, 10);
  file.writeUInt32LE(40, 14);
  file.writeInt32LE(width, 18);
  file.writeInt32LE(height, 22);
  file.writeUInt16LE(1, 26);
  file.writeUInt16LE(24, 28);
  file.writeUInt32LE(row * height, 34);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const from = (y * width + x) * 4;
      const to = 54 + (height - 1 - y) * row + x * 3;
      file[to] = rgba[from + 2];
      file[to + 1] = rgba[from + 1];
      file[to + 2] = rgba[from];
    }
  }
  return file;
}

const browser = await chromium.launch({ channel: "msedge" });
const page = await browser.newPage();
await page.setContent(`<style>${font(400)}${font(700)}</style>`);
await page.evaluate(() =>
  Promise.all([document.fonts.load("400 11px Poppins"), document.fonts.load("700 30px Poppins")]),
);

mkdirSync("src-tauri/installer", { recursive: true });
for (const name of ["sidebar", "header"]) {
  // Drawn at four times the size and scaled down, so edges stay smooth.
  const result = await page.evaluate(render, { name, logo, scale: 4 });
  writeFileSync(`src-tauri/installer/${name}.bmp`, bitmap(result.width, result.height, result.pixels));
  if (process.argv[2]) {
    writeFileSync(`${process.argv[2]}/${name}.png`, Buffer.from(result.preview.split(",")[1], "base64"));
  }
}
await browser.close();
