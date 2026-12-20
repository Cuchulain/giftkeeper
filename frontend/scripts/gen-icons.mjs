// Generates the PWA icons (SVG + PNG) into public/. Outputs are committed; run `pnpm icons` to refresh.
import { Resvg } from '@resvg/resvg-js';
import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const out = join(dirname(fileURLToPath(import.meta.url)), '..', 'public');

const GREEN = '#2f5d50';
const GREEN_DARK = '#244a40';
const CREAM = '#faf6ec';
const GOLD = '#c9a24a';
const BORDEAUX = '#7a2e3a';

// Gift box drawn on a 512x512 canvas; `scale` shrinks it around the centre (maskable safe zone).
function gift(scale) {
  const t = (1 - scale) * 256;
  return `<g transform="translate(${t} ${t}) scale(${scale})">
    <rect x="116" y="228" width="280" height="188" rx="18" fill="${CREAM}"/>
    <rect x="96" y="176" width="320" height="64" rx="18" fill="${CREAM}"/>
    <rect x="96" y="226" width="320" height="14" fill="${BORDEAUX}" opacity="0.18"/>
    <rect x="232" y="176" width="48" height="240" fill="${GOLD}"/>
    <path d="M256 176 C 212 176 168 160 168 128 C 168 100 204 96 228 118 C 244 132 256 176 256 176 Z" fill="${GOLD}"/>
    <path d="M256 176 C 300 176 344 160 344 128 C 344 100 308 96 284 118 C 268 132 256 176 256 176 Z" fill="${GOLD}"/>
    <path d="M256 176 C 224 168 196 150 192 130 C 214 128 238 146 256 176 Z" fill="#a98530" opacity="0.55"/>
  </g>`;
}

function svg({ rounded, scale }) {
  const bg = rounded
    ? `<rect width="512" height="512" rx="112" fill="${GREEN}"/>`
    : `<rect width="512" height="512" fill="${GREEN}"/>`;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">
  <defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${GREEN}"/><stop offset="1" stop-color="${GREEN_DARK}"/></linearGradient></defs>
  ${bg.replace(`fill="${GREEN}"`, 'fill="url(#g)"')}
  ${gift(scale)}
</svg>
`;
}

function png(source, size, file) {
  const resvg = new Resvg(source, { fitTo: { mode: 'width', value: size } });
  writeFileSync(join(out, file), resvg.render().asPng());
}

const rounded = svg({ rounded: true, scale: 1 });
const maskable = svg({ rounded: false, scale: 0.78 });
const flat = svg({ rounded: false, scale: 0.9 });

writeFileSync(join(out, 'icon.svg'), rounded);
writeFileSync(join(out, 'favicon.svg'), rounded);
png(rounded, 192, 'icon-192.png');
png(rounded, 512, 'icon-512.png');
png(maskable, 512, 'icon-maskable-512.png');
png(flat, 180, 'apple-touch-icon.png'); // iOS applies its own rounding, so no transparent corners
console.log('icons written to', out);
