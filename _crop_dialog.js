const sharp = require('sharp');
const path = require('path');

const src = 'C:\\Users\\15719\\AppData\\Local\\Temp\\ScreenShot_2026-09-26_123238_870.png';
const out = path.join(__dirname, 'dialog_cropped.png');

(async () => {
  const img = sharp(src);
  const meta = await img.metadata();
  console.log('size', meta.width, 'x', meta.height, meta.channels);

  const { data, info } = await img.raw().toBuffer({ resolveWithObject: true });
  const w = info.width, h = info.height, ch = info.channels;

  // 收集红色像素边界（边框：R高 G低 B低，较饱和红）
  let minX = w, minY = h, maxX = 0, maxY = 0, count = 0;
  // 同时统计各方向红色像素分布，用于判断边框
  const xs = [], ys = [];
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const i = (y * w + x) * ch;
      const r = data[i], g = data[i + 1], b = data[i + 2];
      // 红色判定：R 明显高于 G/B，且 R 较高
      if (r > 150 && g < 110 && b < 110 && (r - g) > 60 && (r - b) > 60) {
        if (x < minX) minX = x;
        if (y < minY) minY = y;
        if (x > maxX) maxX = x;
        if (y > maxY) maxY = y;
        count++;
        xs.push(x); ys.push(y);
      }
    }
  }
  console.log('red pixels:', count);
  console.log('bbox:', minX, minY, maxX, maxY);
  console.log('bbox size:', (maxX - minX + 1), 'x', (maxY - minY + 1));

  if (count < 10) {
    console.log('too few red pixels, abort');
    return;
  }

  // 裁剪到红色边框外边界
  const left = minX, top = minY, cW = maxX - minX + 1, cH = maxY - minY + 1;
  await sharp(src).extract({ left, top, width: cW, height: cH }).png().toFile(out);
  console.log('saved:', out);
})().catch(e => { console.error(e); process.exit(1); });
