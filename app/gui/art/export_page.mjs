// Scales build_page_art.py's renders (2x) into the download page's assets, and builds og.png and the favicons.
//
//   node app/gui/art/export_page.mjs RENDER_DIR [ASSETS_DIR] [--sheet SHEET.png]
//
// ASSETS_DIR defaults to app/gui/redesign/download/assets. --sheet also writes a contact sheet on #181825
// with every asset at the size the page shows it (mark 192, how-* 160, why-* 64) and at 2x that.

import { createRequire } from "node:module";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const sharp = require("/Users/swap/dev/stackbot-assets/node_modules/sharp");

const here = path.dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
const sheetAt = args.includes("--sheet") ? args.splice(args.indexOf("--sheet"), 2)[1] : null;
const src = args[0];
const out = args[1] || path.join(here, "../redesign/download/assets");
if (!src) {
	console.error("usage: node export_page.mjs RENDER_DIR [ASSETS_DIR] [--sheet SHEET.png]");
	process.exit(2);
}
fs.mkdirSync(out, { recursive: true });

// name -> [page px, budget in KB]
const WEBP = {
	mark: [768, 150],
	"how-install": [512, 90],
	"how-capture": [512, 90],
	"how-lift": [512, 90],
	"why-potassium": [256, 40],
	"why-server": [256, 40],
	"why-keys": [256, 40],
	"why-ui": [256, 40],
};

const render = (name) => path.join(src, name + ".png");
const kb = (file) => (fs.statSync(file).size / 1024).toFixed(1);

for (const [name, [px, budget]] of Object.entries(WEBP)) {
	const file = path.join(out, name + ".webp");
	// step quality down only if a file would go over its budget
	for (const q of [85, 80, 75, 70]) {
		await sharp(render(name)).resize(px, px, { kernel: "lanczos3" })
			.webp({ quality: q, alphaQuality: 90, effort: 6, smartSubsample: true }).toFile(file);
		if (fs.statSync(file).size <= budget * 1024) break;
	}
	console.log(name + ".webp", px, kb(file) + " KB", "(budget " + budget + ")");
}

// og.png: luaulifter's dark background, a faint lavender grid fading out from a glow behind the mark,
// the mark large on the left, the right side left empty for the page's title; lavender rule along the bottom
{
	const W = 1200, H = 630, M = 400, mx = 110, my = (H - M) / 2 - 6;
	const cx = mx + M / 2, cy = my + M / 2;
	let grid = "";
	for (let x = 0; x <= W; x += 40) grid += `<line x1="${x}" y1="0" x2="${x}" y2="${H}"/>`;
	for (let y = 0; y <= H; y += 40) grid += `<line x1="0" y1="${y}" x2="${W}" y2="${y}"/>`;
	const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}">
	<defs>
		<radialGradient id="fade" cx="${cx}" cy="${cy}" r="760" gradientUnits="userSpaceOnUse">
			<stop offset="0" stop-color="#fff" stop-opacity="1"/><stop offset="1" stop-color="#fff" stop-opacity="0"/>
		</radialGradient>
		<mask id="m"><rect width="${W}" height="${H}" fill="url(#fade)"/></mask>
		<radialGradient id="glowB" cx="${cx}" cy="${cy}" r="330" gradientUnits="userSpaceOnUse">
			<stop offset="0" stop-color="#6ea8fe" stop-opacity="0.30"/><stop offset="1" stop-color="#6ea8fe" stop-opacity="0"/>
		</radialGradient>
		<radialGradient id="glowL" cx="${cx + 170}" cy="${cy - 90}" r="420" gradientUnits="userSpaceOnUse">
			<stop offset="0" stop-color="#b4befe" stop-opacity="0.12"/><stop offset="1" stop-color="#b4befe" stop-opacity="0"/>
		</radialGradient>
	</defs>
	<rect width="${W}" height="${H}" fill="#0a0a0c"/>
	<g mask="url(#m)" stroke="#b4befe" stroke-opacity="0.07" stroke-width="1">${grid}</g>
	<rect width="${W}" height="${H}" fill="url(#glowL)"/>
	<rect width="${W}" height="${H}" fill="url(#glowB)"/>
	<rect y="${H - 6}" width="${W}" height="6" fill="#b4befe"/>
</svg>`;
	const mark = await sharp(render("mark")).resize(M, M, { kernel: "lanczos3" }).png().toBuffer();
	const file = path.join(out, "og.png");
	await sharp(Buffer.from(svg)).composite([{ input: mark, left: mx, top: Math.round(my) }])
		.flatten({ background: "#0a0a0c" }).removeAlpha().png({ compressionLevel: 9, palette: false }).toFile(file);
	console.log("og.png", W + "x" + H, kb(file) + " KB", "(budget 300)");
}

// favicons, from the mark render: the 32 px one transparent; the touch icon on the page background
// (iOS fills transparency with black and rounds the corners itself)
{
	const f32 = path.join(out, "favicon-32.png");
	await sharp(render("mark")).resize(32, 32, { kernel: "lanczos3" }).png({ compressionLevel: 9 }).toFile(f32);
	const touch = path.join(out, "apple-touch-icon.png");
	const inner = await sharp(render("mark")).resize(160, 160, { kernel: "lanczos3" }).png().toBuffer();
	await sharp({ create: { width: 180, height: 180, channels: 4, background: "#0a0a0c" } })
		.composite([{ input: inner, left: 10, top: 10 }]).flatten({ background: "#0a0a0c" }).removeAlpha()
		.png({ compressionLevel: 9 }).toFile(touch);
	console.log("favicon-32.png", kb(f32) + " KB;", "apple-touch-icon.png", kb(touch) + " KB");
}

// contact sheet: row 1 at display size, row 2 at 2x display size, on #181825; og below
if (sheetAt) {
	const show = [["mark", 192], ["how-install", 160], ["how-capture", 160], ["how-lift", 160],
		["why-potassium", 64], ["why-server", 64], ["why-keys", 64], ["why-ui", 64]];
	const pad = 24, rowH = [192, 384];
	const widths = show.map(([, s]) => s);
	const W = pad + widths.reduce((a, s) => a + s * 2 + pad, 0);
	const ogW = 600, ogH = 315;
	const H = pad + rowH[0] + pad + rowH[1] + pad + ogH + pad;
	const layers = [];
	for (const [r, scale] of [[0, 1], [1, 2]]) {
		let x = pad;
		const top = r === 0 ? pad : pad + rowH[0] + pad;
		for (const [name, s] of show) {
			const sz = s * scale;
			const buf = await sharp(path.join(out, name + ".webp")).resize(sz, sz, { kernel: "lanczos3" }).png().toBuffer();
			layers.push({ input: buf, left: x, top: top + Math.round((rowH[r] - sz) / 2) });
			x += s * 2 + pad;
		}
	}
	const og = await sharp(path.join(out, "og.png")).resize(ogW, ogH).png().toBuffer();
	const ogTop = pad + rowH[0] + pad + rowH[1] + pad;
	layers.push({ input: og, left: pad, top: ogTop });
	const fav = await sharp(path.join(out, "favicon-32.png")).png().toBuffer();
	const touch = await sharp(path.join(out, "apple-touch-icon.png")).png().toBuffer();
	layers.push({ input: fav, left: pad + ogW + pad, top: ogTop });
	layers.push({ input: touch, left: pad + ogW + pad + 32 + pad, top: ogTop });
	await sharp({ create: { width: W, height: H, channels: 4, background: "#181825" } })
		.composite(layers).png().toFile(sheetAt);
	console.log("sheet ->", sheetAt);
}
