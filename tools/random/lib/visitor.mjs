// A visitor of the UI: a browser page with random clicks, keys and values.
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { ROOT, pause } from './station.mjs';

const { chromium } = createRequire(join(ROOT, 'web/package.json'))('@playwright/test');

const KEYS = [
  ...['Space', 'Enter', 'Escape', 'Escape', 'Tab', 'PageUp', 'PageDown', 'Shift+ArrowUp', 'F2'],
  ...',.[]09acdfgjklnpsuvz?'.split(''),
];
const VIEWS = [
  '',
  '#history',
  '#history',
  '#settings',
  '#settings/camera',
  '#settings/sound',
  '#tools',
  '#diagnostics',
];
const TEXTS = ['x', '', 'Šošić ♥', '<b>', 'a'.repeat(300)];
const NUMBERS = ['0', '1', '-1', '5', '10', '100', '1e9', '', '0.5'];
const TEXT_FIELDS = ['number', 'text', 'search', 'range', 'date', 'time'];
const CONTROLS =
  'button, select, input, textarea, summary, [role=tab], a, .u-over, canvas.target-canvas, tr[data-number]';
/** The time of one click. A control that moves or that a dialog covers is no defect here. */
const ACTION_LIMIT_MS = 400;

/**
 * Chromium writes each answer with an error status to the console. The
 * test looks at the answer itself, so this line gives no information.
 */
const ANSWER_LINE = /^Failed to load resource: the server responded with a status of/;

/**
 * The station breaks the picture stream off when the camera goes away, also
 * the simulated one after "Inject camera disconnect". The page shows that
 * the camera is lost, and Chromium writes this line for the stream.
 */
const isEndOfPictures = (text, url) =>
  text.includes('net::ERR_INCOMPLETE_CHUNKED_ENCODING') && /\/cameras\/[^/]+\/preview(\?|$)/.test(url);

export const startBrowser = () => chromium.launch();

export class Visitor {
  constructor(context, random, base, name) {
    this.context = context;
    this.random = random;
    this.base = base;
    this.name = name;
    this.actions = 0;
    this.nextShot = Date.now() + 4000;
  }

  /** Opens the page. Most visitors use the advanced mode: it has more controls. */
  async open(browser, { width = 1366, height = 768 } = {}) {
    this.browserContext = await browser.newContext({ viewport: { width, height }, acceptDownloads: false });
    if (this.random.chance(0.7)) {
      await this.browserContext.addInitScript(() => {
        const key = 'oosst.v1.view.ui.mode';
        if (!localStorage.getItem(key)) localStorage.setItem(key, 'advanced');
      });
    }
    this.page = await this.browserContext.newPage();
    this.watch(this.page);
    // A link can open a second page. The test uses the first one only.
    this.browserContext.on('page', (page) => page.close().catch(() => {}));
    await this.page.goto(this.base);
    await this.page.waitForTimeout(800);
  }

  /** Reports each error of the page, of the console and of the answers of the station. */
  watch(page) {
    const { report } = this.context;
    page.on('pageerror', (error) => this.defect(`error of the page: ${error.message}`, error.stack));
    page.on('console', (message) => {
      const text = message.text();
      const { url } = message.location();
      if (message.type() !== 'error' || ANSWER_LINE.test(text) || isEndOfPictures(text, url)) return;
      this.defect(`console error: ${text.slice(0, 200)}`, `${url} ${text.slice(200, 1500)}`);
    });
    page.on('crash', () => this.defect('the page crashed'));
    page.on('dialog', (dialog) => {
      this.log(`browser dialog "${dialog.message().slice(0, 40)}"`);
      (this.random.chance(0.7) ? dialog.accept() : dialog.dismiss()).catch(() => {});
    });
    page.on('response', async (response) => {
      const status = response.status();
      if (status < 400) return;
      const request = response.request();
      const text = await response.text().catch(() => '');
      const route = `${request.method()} ${new URL(response.url()).pathname}`.replace(
        /[0-9a-f]{8}-[0-9a-f-]{27}/g,
        '{id}',
      );
      // A refusal can be correct, for example when another visitor ended the
      // session. An answer 400 means that the page sent a wrong value.
      report.count(`refused ${route} ${status}`);
      const details = `${(request.postData() ?? '').slice(0, 300)} -> ${text.slice(0, 300)}`;
      if (status === 500) this.defect(`${route}: status 500`, details);
      else if (!/"(code|errors)"/.test(text) && text !== '')
        this.defect(`${route}: status ${status} without an error code`, details);
    });
  }

  defect(key, details) {
    this.context.report.defect(key, `${this.name}: ${details ?? ''}`);
  }

  log(text) {
    this.context.report.action(`${this.name}: ${text}`);
  }

  /** Sends one request of the test with the page, so that the browser sends its headers. */
  async post(path, data) {
    const answer = await this.page.request.post(`${this.base}/api/v1/${path}`, { data }).catch(() => null);
    this.log(`POST ${path} ${JSON.stringify(data).slice(0, 100)} -> ${answer?.status()}`);
    return answer?.ok() ?? false;
  }

  async newSession() {
    await this.post('session', {
      title: 'random',
      target_id: this.random.pick(['issf_10m_air_pistol', 'issf_10m_air_rifle']),
      input_mode: this.random.pick(['simulator', 'camera']),
    });
    await this.post('session/action', { name: 'session.start', args: {} });
  }

  /** Does random actions until the end of the test. With `sessions`, the visitor also shoots. */
  async play({ sessions = true } = {}) {
    if (sessions) await this.newSession();
    while (Date.now() < this.context.end()) {
      this.actions += 1;
      if (sessions && Date.now() > this.nextShot) {
        this.nextShot = Date.now() + 4000;
        const shot = await this.post('session/action', { name: 'sim.shot', args: {} });
        if (!shot && this.random.chance(0.3)) await this.newSession();
      }
      try {
        await this.act();
      } catch (error) {
        // The control moved, or another part covers it: the next action
        // takes another one. A dead page is a defect.
        if (/crashed|has been closed|Target closed/.test(String(error))) {
          this.defect(`the browser stopped: ${error.message.split('\n')[0]}`, error.stack);
          return;
        }
      }
      if (this.actions % 10 === 0) await this.checkView();
    }
    await this.checkView();
  }

  /** A part of the page with an error shows a message in place of its content (NFR-REL-007). */
  async checkView() {
    const texts = await this.page
      .locator('.view-error')
      .allTextContents()
      .catch(() => []);
    if (texts.length > 0) this.defect(`a part of the page shows an error: ${texts.join(' ').slice(0, 200)}`);
  }

  async act() {
    const { page, random } = this;
    if (random.chance(0.15)) {
      const key = random.pick(KEYS);
      this.log(`key ${key}`);
      await page.keyboard.press(key);
    } else if (random.chance(0.01)) {
      this.log('reload');
      await page.reload();
      await page.waitForTimeout(600);
    } else if (random.chance(0.05)) {
      const view = random.chance(0.15) ? 'coach' : random.pick(VIEWS);
      this.log(`go to "${view}"`);
      await page.goto(`${this.base}/${view}`);
      await page.waitForTimeout(400);
    } else {
      await this.useControl();
      await page.waitForTimeout(random.chance(0.2) ? 250 : 20);
    }
  }

  async useControl() {
    const { random } = this;
    const numbers = [random.next(), random.next(), random.next()];
    const handle = await this.page.evaluateHandle(pickControl, { selector: CONTROLS, numbers });
    const control = handle.asElement();
    if (!control) return;
    const { tag, type, name, options } = await control.evaluate(describeControl);
    const timeout = ACTION_LIMIT_MS;
    if (tag === 'SELECT') {
      if (options.length === 0) return;
      const option = random.pick(options);
      this.log(`select "${name}" = ${option}`);
      await control.selectOption(option, { timeout });
    } else if (tag === 'TEXTAREA' || (tag === 'INPUT' && TEXT_FIELDS.includes(type))) {
      const value = this.fieldValue(type);
      this.log(`field "${name}" = ${value.slice(0, 12)}`);
      await control.fill(value, { timeout });
      if (random.chance(0.6)) await control.press('Enter', { timeout });
      else await control.evaluate((element) => element.blur());
    } else {
      const button = random.chance(0.04) ? 'right' : 'left';
      this.log(`${button} click on ${tag.toLowerCase()} "${name}"`);
      await control.click({ timeout, button });
    }
  }

  fieldValue(type) {
    if (type === 'range') return String(this.random.below(100));
    if (type === 'number') return this.random.pick(NUMBERS);
    if (type === 'date') return '2026-12-01';
    if (type === 'time') return '10:00';
    return this.random.pick(TEXTS);
  }

  /** A new page of the same browser profile, for a comparison with the first one. */
  async openSecondPage() {
    this.browserContext.removeAllListeners('page');
    return this.browserContext.newPage();
  }

  /** What the page shows now, without the parts that change with the time. */
  static async shown(page) {
    await pause(1500);
    for (let times = 0; times < 3; times += 1) await page.keyboard.press('Escape');
    return page.evaluate(() => {
      const texts = (selector) =>
        [...document.querySelectorAll(selector)].map((element) =>
          element.innerText.replace(/\s+/g, ' ').trim(),
        );
      return {
        headings: texts('h1, h2').slice(0, 6),
        shots: texts('tr[data-number]'),
        sessions: texts('.history-library button').slice(0, 12),
        phase: texts('[data-testid=timer-phase]'),
      };
    });
  }
}

/** Runs in the page: one control that the user can reach now. */
function pickControl({ selector, numbers }) {
  const [choice, outside, scrolled] = numbers;
  const canUse = (element) => {
    if (element.disabled || element.type === 'file') return false;
    // A link to another site or a download leaves the page.
    if (element.tagName === 'A' && (element.target === '_blank' || element.download)) return false;
    const box = element.getBoundingClientRect();
    if (!(box.width > 2 && box.height > 2)) return false;
    // Some controls are outside the window. The click scrolls to them.
    if (box.top < 0 || box.bottom > innerHeight) {
      return scrolled < 0.5 && getComputedStyle(element).visibility !== 'hidden';
    }
    const top = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2);
    return Boolean(
      top && (element.contains(top) || top.contains(element) || top.closest('label')?.contains(element)),
    );
  };
  const all = [...document.querySelectorAll(selector)].filter(canUse);
  const dialog = [...document.querySelectorAll('[role=dialog], dialog[open]')].at(-1);
  const inside = dialog ? all.filter((element) => dialog.contains(element)) : [];
  const list = inside.length > 0 && outside < 0.9 ? inside : all;
  return list[Math.floor(choice * list.length)] ?? null;
}

/** Runs in the page: the name and the kind of a control. */
function describeControl(element) {
  const label =
    element.getAttribute('aria-label') || element.textContent || element.closest('label')?.textContent;
  return {
    tag: element.tagName,
    type: element.type,
    name: (label || String(element.className)).trim().replace(/\s+/g, ' ').slice(0, 40),
    options:
      element.tagName === 'SELECT' ? [...element.options].filter((o) => !o.disabled).map((o) => o.value) : [],
  };
}
