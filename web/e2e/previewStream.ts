import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import type { Page } from '@playwright/test';

/**
 * A preview stream for a mocked camera (docs/17 §3.5.3, `framing=length`):
 * one picture, then the stream stays open as the stream of a station. A
 * fulfilled route cannot do that, because its answer ends.
 */
export class PreviewStream {
  private constructor(
    private readonly server: Server,
    private readonly picture: { bytes: Buffer },
  ) {}

  static async start(): Promise<PreviewStream> {
    const picture = { bytes: Buffer.alloc(0) };
    const server = createServer((_request, response) => {
      const length = Buffer.alloc(4);
      length.writeUInt32LE(picture.bytes.length);
      response.writeHead(200, { 'Content-Type': 'application/octet-stream', 'Cache-Control': 'no-store' });
      response.write(Buffer.concat([length, picture.bytes]));
    });
    await new Promise<void>((ready) => server.listen(0, '127.0.0.1', ready));
    return new PreviewStream(server, picture);
  }

  /** The address for `route.continue`. */
  get url(): string {
    return `http://127.0.0.1:${(this.server.address() as AddressInfo).port}/`;
  }

  /** Draws the picture in the browser: 640×480 px with a black disc of 160 px. */
  async draw(page: Page): Promise<void> {
    const jpeg = await page.evaluate(() => {
      const canvas = document.createElement('canvas');
      canvas.width = 640;
      canvas.height = 480;
      const context = canvas.getContext('2d');
      if (!context) throw new Error('Canvas context unavailable');
      context.fillStyle = '#eeeeee';
      context.fillRect(0, 0, canvas.width, canvas.height);
      context.fillStyle = '#111111';
      context.beginPath();
      context.arc(320, 240, 80, 0, Math.PI * 2);
      context.fill();
      return canvas.toDataURL('image/jpeg').split(',')[1];
    });
    this.picture.bytes = Buffer.from(jpeg, 'base64');
  }

  close(): void {
    this.server.close();
    this.server.closeAllConnections();
  }
}
