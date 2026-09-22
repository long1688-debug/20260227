const sharp = require('sharp');
const src = 'C:\\Users\\15719\\AppData\\Local\\Temp\\ScreenShot_2026-09-26_123238_870.png';

(async () => {
  const { data, info } = await sharp(src).raw().toBuffer({ resolveWithObject: true });
  const w = info.width, h = info.height, ch = info.channels;
  console.log('size', w, 'x', h, 'ch', ch);

  // 统计各种"偏红"像素，宽松判定
  const buckets = { strict: 0, loose: 0, reddish: 0 };
  let minX = w, minY = h, maxX = 0, maxY = 0;
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const i = (y * w + x) * ch;
      const r = data[i], g = data[i + 1], b = data[i + 2];
      // 宽松：R 最大且 R 较高，R 与 G 差距明显
      if (r > 120 && r > g + 40 && r > b + 40) {
        buckets.reddish++;
        if (r > 150 && g < 120 && b < 120) {
          buckets.loose++;
          if (x < minX) minX = x;
          if (y < minY) minY = y;
          if (x > maxX) maxX = x;
          if (y > maxY) maxY = y;
          if (r > 180 && g < 80 && b < 80) buckets.strict++;
        }
      }
    }
  }
  console.log('buckets', buckets);
  console.log('loose bbox', minX, minY, maxX, maxY, 'size', maxX - minX + 1, 'x', maxY - minY + 1);

  // 输出红色像素的坐标样本
  const samples = [];
  for (let y = 0; y < h && samples.length < 20; y++) {
    for (let x = 0; x < w && samples.length < 20; x++) {
      const i = (y * w + x) * ch;
      const r = data[i], g = data[i + 1], b = data[i + 2];
      if (r > 150 && g < 120 && b < 120 && r > g + 40 && r > b + 40) {
        samples.push([x, y, r, g, b]);
      }
    }
  }
  console.log('samples', samples);
})().catch(e => { console.error(e); process.exit(1); });
