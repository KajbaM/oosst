/**
 * The parts that all images for social media have (FR-REP-010, FR-HUB-018):
 * the format, the colours, the mark and the origin. An image has one look,
 * also when the page has the light theme.
 */

export type ShareFormat = 'portrait' | 'story';
export const SHARE_WIDTH = 1080;
export const SHARE_HEIGHT: Record<ShareFormat, number> = { portrait: 1350, story: 1920 };

export const COLORS = {
  top: '#1b2a1c',
  bottom: '#0b0f0c',
  panel: '#161d18',
  line: '#33422f',
  text: '#f3f6f0',
  soft: '#a9b5a4',
  accent: '#8ed35b',
  best: '#f07145',
  other: 'rgba(142, 211, 91, 0.72)',
  chip: 'rgba(11, 15, 12, 0.86)',
};
export const MARGIN = 72;

export type Context = CanvasRenderingContext2D;

export function rounded(
  context: Context,
  x: number,
  y: number,
  width: number,
  height: number,
  radius: number,
) {
  context.beginPath();
  context.moveTo(x + radius, y);
  context.arcTo(x + width, y, x + width, y + height, radius);
  context.arcTo(x + width, y + height, x, y + height, radius);
  context.arcTo(x, y + height, x, y, radius);
  context.arcTo(x, y, x + width, y, radius);
  context.closePath();
}

/** Writes `text` in one line. A text that is too long gets a smaller font. */
export function line(
  context: Context,
  text: string,
  x: number,
  y: number,
  options: { size: number; width: number; weight?: number; color?: string; align?: CanvasTextAlign },
): number {
  const { width, weight = 400, color = COLORS.text, align = 'left' } = options;
  let { size } = options;
  const font = () => `${weight} ${size}px system-ui, "Segoe UI", Roboto, sans-serif`;
  context.font = font();
  const measured = context.measureText(text).width;
  if (measured > width) {
    size = Math.max(14, Math.floor((size * width) / measured));
    context.font = font();
  }
  context.fillStyle = color;
  context.textAlign = align;
  context.textBaseline = 'alphabetic';
  context.fillText(text, x, y);
  return Math.min(measured, width);
}

/** The mark of the top bar: the crosshair in its square (`favicon.svg`). */
function mark(context: Context, x: number, y: number, size: number) {
  context.save();
  context.translate(x, y);
  context.scale(size / 24, size / 24);
  context.fillStyle = COLORS.bottom;
  context.strokeStyle = COLORS.accent;
  context.lineWidth = 0.9;
  rounded(context, 0, 0, 24, 24, 4);
  context.fill();
  context.stroke();
  context.lineWidth = 1.7;
  context.lineCap = 'round';
  context.beginPath();
  context.arc(12, 12, 7, 0, Math.PI * 2);
  for (const [fromX, fromY, toX, toY] of [
    [19, 12, 16, 12],
    [8, 12, 5, 12],
    [12, 8, 12, 5],
    [12, 19, 12, 16],
  ]) {
    context.moveTo(fromX, fromY);
    context.lineTo(toX, toY);
  }
  context.stroke();
  context.restore();
}

/** The canvas of an image with its measures. */
export interface ImagePage {
  context: Context;
  height: number;
  story: boolean;
  /** The y position of the mark. */
  top: number;
  /** The right edge of the content and its width. */
  right: number;
  inner: number;
}

/**
 * Starts an image: the size, the background, the mark and the `details`
 * beside it. Returns null when the browser has no canvas.
 */
export function openImage(
  canvas: HTMLCanvasElement,
  format: ShareFormat,
  texts: (string | null)[],
): ImagePage | null {
  const height = SHARE_HEIGHT[format];
  canvas.width = SHARE_WIDTH;
  canvas.height = height;
  const context = canvas.getContext('2d');
  if (!context) return null;
  const story = format === 'story';
  const inner = SHARE_WIDTH - 2 * MARGIN;

  const background = context.createLinearGradient(0, 0, SHARE_WIDTH * 0.4, height);
  background.addColorStop(0, COLORS.top);
  background.addColorStop(0.55, COLORS.bottom);
  context.fillStyle = background;
  context.fillRect(0, 0, SHARE_WIDTH, height);

  // A story keeps the top free for the buttons of the app.
  const top = story ? 190 : 56;
  mark(context, MARGIN, top, 68);
  const nameWidth = line(context, 'OOSST', MARGIN + 88, top + 50, { size: 46, width: 300, weight: 800 });
  const right = SHARE_WIDTH - MARGIN;
  const width = inner - 88 - nameWidth - 40;
  const details = texts.filter((text): text is string => Boolean(text));
  const first = details.shift();
  if (first) line(context, first, right, top + 28, { size: 28, width, weight: 600, align: 'right' });
  if (details.length)
    line(context, details.join(' · '), right, top + 64, {
      size: 24,
      width,
      color: COLORS.soft,
      align: 'right',
    });
  return { context, height, story, top, right, inner };
}

/** The y position of the origin. A story keeps the bottom free for the app. */
export const footerLine = (format: ShareFormat) => SHARE_HEIGHT[format] - (format === 'story' ? 220 : 54);

/** The origin of the image: the tagline and the address of the project. */
export function drawOrigin(
  { context, right, inner }: ImagePage,
  y: number,
  tagline: string,
  address: string | null,
) {
  const addressWidth = address
    ? line(context, address, right, y, {
        size: 26,
        width: inner / 2,
        weight: 700,
        color: COLORS.accent,
        align: 'right',
      })
    : 0;
  line(context, tagline, MARGIN, y, { size: 26, width: inner - addressWidth - 30, color: COLORS.soft });
}
