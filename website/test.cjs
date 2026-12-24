const { test, before, after } = require('node:test');
const assert = require('node:assert/strict');
const { chromium } = require('playwright');
const { resolve } = require('node:path');
const { pathToFileURL } = require('node:url');

const base = process.env.SITE_URL || pathToFileURL(resolve('target/website/public/index.html')).href;
const releases = 'https://github.com/xbadmojox/Dispatcher/releases/download/v0.2.4/';
const local = new URL(base).protocol === 'file:';
function address(lang, product = false) {
  const name = product ? (local ? 'dispatcher.html' : 'dispatcher') : local ? 'index.html' : '';
  return new URL((lang === 'en' ? 'en/' : '') + name, base).href;
}
let browser;

before(async () => {
  browser = await chromium.launch({ channel: 'chrome' });
});
after(async () => browser?.close());

const projectNames = [
  [
    'Проекты Sreda',
    ['Dispatcher Доступен', 'Проводник В планах', 'Настройки В планах', 'Панель задач В планах'],
  ],
  [
    'Sreda projects',
    ['Dispatcher Available', 'File Explorer Planned', 'Settings Planned', 'Taskbar Planned'],
  ],
];

test('Sreda lists Dispatcher before the three planned projects in both languages', async (t) => {
  const page = await open(t, 360);
  for (const [label, projects] of projectNames) {
    const list = page.getByRole('list', { name: label });
    const rows = list.getByRole('listitem');
    // Keep names and status readable before CSS loads and for text-only clients.
    const normalize = (text) => text.replace(/\s+/g, ' ').trim();
    assert.deepEqual((await rows.allTextContents()).map(normalize), projects);
    await page.waitForLoadState('load');
    assert.deepEqual((await rows.allInnerTexts()).map(normalize), projects);
    assert.ok(await page.getByRole('banner').getByRole('link', { name: 'Sreda', exact: true }).isVisible());
    const heading = page.getByRole('heading', { level: 1 });
    const ru = label === 'Проекты Sreda';
    const lang = ru ? 'ru' : 'en';
    assert.match(await heading.innerText(), /Sreda/);
    assert.equal(await page.locator('a[href*="/releases/download/"], video').count(), 0);
    const box = await list.boundingBox();
    assert.ok(box.y + box.height <= (await heading.boundingBox()).y);
    assert.equal(await list.getByRole('link').count(), 1);
    const cta = page.getByRole('link', { name: ru ? 'Открыть Dispatcher' : 'Explore Dispatcher' });
    assert.equal(await cta.evaluate((a) => a.href), address(lang, true));
    const star = page.getByRole('link', { name: ru ? 'Поставить звезду на GitHub' : 'Star on GitHub' });
    assert.equal(await star.getAttribute('href'), 'https://github.com/xbadmojox/Dispatcher');
    await rows.first().getByRole('link').click();
    await page.waitForLoadState('load');
    assert.equal(page.url(), address(lang, true));
    assert.match(await heading.innerText(), /Dispatcher/);
    assert.ok(
      await heading.evaluate(
        (h) => h.getBoundingClientRect().top >= 0 && h.getBoundingClientRect().bottom <= innerHeight,
      ),
    );
    await page.getByRole('banner').getByRole('link', { name: 'Sreda', exact: true }).click();
    await page.waitForLoadState('load');
    assert.equal(page.url(), address(lang));
    if (ru) await page.getByRole('link', { name: 'English' }).click();
  }
});

function outsideList(bounds) {
  // Use the left margin, away from the links in the product header.
  return [Math.floor(bounds.x / 2), Math.floor(bounds.y + bounds.height / 2)];
}

test('a direct mouse click on the arrow opens the projects and a second click closes them', async (t) => {
  const page = await open(t, 1280, true);
  const arrow = page.getByRole('button', { name: 'Проекты Sreda' });
  const projects = page.getByRole('list', { name: 'Проекты Sreda' });
  await arrow.click();
  assert.ok(await projects.isVisible());
  await arrow.click();
  assert.equal(await projects.isVisible(), false);
});

test('hovering over Sreda on Dispatcher lets the pointer reach even the last project', async (t) => {
  const page = await open(t, 1280, true);
  const brand = page.getByRole('banner').getByRole('link', { name: 'Sreda', exact: true });
  for (const [label, projects] of projectNames) {
    const list = page.getByRole('list', { name: label });
    const lang = label === 'Sreda projects' ? 'en' : 'ru';
    await page.goto(address(lang, true));
    assert.equal(await list.isVisible(), false);
    await brand.hover();
    assert.ok(await list.isVisible(), 'Hovering over Sreda should reveal the project list');
    const links = list.getByRole('link');
    assert.deepEqual(
      (await links.allInnerTexts()).map((s) => s.replace(/\s+/g, ' ').trim()),
      projects,
    );
    const last = await links.last().boundingBox();
    await page.mouse.move(last.x + last.width / 2, last.y + last.height / 2, { steps: 20 });
    assert.ok(await list.isVisible());
    await page.mouse.move(...outsideList(await list.boundingBox()));
    assert.equal(await list.isVisible(), false);
    await brand.hover();
    await links.last().click();
    await page.waitForURL((url) => url.href.startsWith(address(lang) + '#'));
    assert.equal(page.url().split('#')[0], address(lang));
    assert.equal(
      await page.locator(':target').getByRole('heading').innerText(),
      lang === 'ru' ? 'Панель задач' : 'Taskbar',
    );
  }
});

test('the project picker supports Tab, Escape and a return to the current Dispatcher heading', async (t) => {
  const page = await open(t, 960, true);
  const trigger = page.getByRole('button', { name: 'Проекты Sreda' });
  const list = page.getByRole('list', { name: 'Проекты Sreda' });
  assert.equal(await trigger.count(), 1);
  await trigger.press('Enter');
  assert.equal(await trigger.getAttribute('aria-expanded'), 'true');
  await page.keyboard.press('Tab');
  const current = list.getByRole('link', { name: /Dispatcher/ });
  assert.ok(await current.evaluate((a) => a === document.activeElement));
  await page.keyboard.press('Escape');
  assert.ok(await trigger.evaluate((b) => b === document.activeElement));
  assert.equal(await list.isVisible(), false);
  await trigger.press('Space');
  await page.keyboard.press('Shift+Tab');
  assert.equal(await list.isVisible(), false);
  await trigger.press('Enter');
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await page.waitForURL(address('ru', true) + '#dispatcher');
  assert.equal(await list.isVisible(), false);
  assert.equal(await page.locator(':target').innerText(), 'Dispatcher');
});

test('touch navigation switches between projects and page links without covering the other menu', async (t) => {
  const page = await browser.newPage({ viewport: { width: 320, height: 640 }, hasTouch: true });
  t.after(() => page.close());
  page.setDefaultTimeout(4000);
  await page.goto(address('en', true));
  const projects = page.getByRole('button', { name: 'Sreda projects' });
  const menu = page.getByRole('button', { name: 'Menu', exact: true });
  const list = page.getByRole('list', { name: 'Sreda projects' });
  assert.equal(await projects.count(), 1);
  await menu.tap();
  await projects.tap();
  assert.equal(await menu.getAttribute('aria-expanded'), 'false');
  const bounds = await list.boundingBox();
  assert.ok(bounds && bounds.x >= 0 && bounds.x + bounds.width <= 320 && bounds.y + bounds.height <= 640);
  await menu.tap();
  assert.equal(await list.isVisible(), false);
  assert.equal(await menu.getAttribute('aria-expanded'), 'true');
  await projects.tap();
  await page.touchscreen.tap(...outsideList(bounds));
  assert.equal(await list.isVisible(), false);
  await projects.tap();
  await list.getByRole('link', { name: /File Explorer/ }).tap();
  await page.waitForURL((url) => url.href.startsWith(address('en') + '#'));
  assert.equal(page.url().split('#')[0], address('en'));
  assert.equal(await page.locator(':target').getByRole('heading').innerText(), 'File Explorer');
});

test('old product bookmarks keep language, query and section', async (t) => {
  const page = await open(t);
  for (const [lang, hash] of [
    ['ru', 'install'],
    ['en', 'features'],
    ['ru', 'faq'],
    ['en', 'dispatcher'],
  ]) {
    const suffix = '?ref=bookmark#' + hash;
    await page.goto(address(lang) + suffix);
    await page.waitForURL(address(lang, true) + suffix);
    assert.ok(await page.locator(':target').isVisible());
  }
});

test('the invitation after the FAQ links to Dispatcher on GitHub in both languages', async (t) => {
  const page = await open(t, 320, true);
  for (const name of ['Поставить звезду на GitHub', 'Star on GitHub']) {
    const star = page.getByRole('link', { name, exact: true });
    assert.equal(await star.count(), 1);
    assert.equal(await star.getAttribute('href'), 'https://github.com/xbadmojox/Dispatcher');
    await page.waitForLoadState('load');
    const faq = await page.locator('summary').last().boundingBox();
    const link = await star.boundingBox();
    assert.ok(link.y >= faq.y + faq.height && link.x >= 0 && link.x + link.width <= 320);
    if (name === 'Поставить звезду на GitHub') await page.getByRole('link', { name: 'English' }).click();
  }
});

test('home and product have distinct metadata and matching translations', async (t) => {
  const page = await open(t);
  const titles = new Set(),
    descriptions = new Set();
  for (const product of [false, true]) {
    const links = product
      ? { ru: 'https://sreda.win/dispatcher', en: 'https://sreda.win/en/dispatcher' }
      : { ru: 'https://sreda.win/', en: 'https://sreda.win/en/' };
    for (const lang of ['ru', 'en']) {
      if (lang === 'ru') await page.goto(address(lang, product));
      await page.waitForLoadState('load');
      assert.equal(page.url(), address(lang, product));
      assert.equal(await page.locator('html').getAttribute('lang'), lang);
      assert.deepEqual(await page.locator('link[rel=canonical]').evaluateAll((ls) => ls.map((l) => l.href)), [
        links[lang],
      ]);
      for (const [code, url] of Object.entries(links)) {
        assert.equal(
          await page.locator('link[rel=alternate][hreflang=' + code + ']').getAttribute('href'),
          url,
        );
      }
      const title = await page.title();
      assert.match(title, product ? /Dispatcher.*Windows 11.*Sreda/ : /^Sreda.*Windows/);
      titles.add(title);
      const description = await page.locator('meta[name=description]').getAttribute('content');
      assert.ok(description);
      descriptions.add(description);
      assert.equal(await page.locator('meta[property="og:url"]').getAttribute('content'), links[lang]);
      assert.equal(await page.locator('meta[property="og:image"]').count(), 1, 'Shared links need a preview');
      const schema = JSON.parse(await page.locator('script[type="application/ld+json"]').textContent());
      assert.equal(schema['@graph'].find((s) => s['@type'] === 'WebPage').url, links[lang]);
      assert.equal(schema['@graph'].find((s) => s['@type'] === 'WebSite').name, 'Sreda');
      assert.ok(
        await page.getByRole('contentinfo').getByRole('link', { name: 'Sreda', exact: true }).isVisible(),
      );
      if (lang === 'ru') await page.getByRole('link', { name: 'English' }).click();
    }
    await page.getByRole('link', { name: 'Русский' }).click();
    await page.waitForLoadState('load');
    assert.equal(page.url(), address('ru', product));
  }
  assert.equal(titles.size, 4);
  assert.equal(descriptions.size, 4);
});

test('the robots file points to a sitemap of only the four published pages', async (t) => {
  const page = await open(t);
  async function read(name) {
    const url = new URL(name, base);
    if (url.protocol === 'file:') return require('node:fs/promises').readFile(url, 'utf8');
    const response = await page.request.get(url.href);
    assert.equal(response.status(), 200);
    return response.text();
  }
  const robots = await read('robots.txt');
  assert.doesNotMatch(robots, /^\s*Disallow:\s*\/\s*(?:#.*)?$/im);
  assert.match(robots, /^Sitemap: https:\/\/sreda\.win\/sitemap\.xml\s*$/m);
  const urls = await page.evaluate(
    (xml) => {
      const doc = new DOMParser().parseFromString(xml, 'application/xml');
      return Array.from(
        doc.getElementsByTagNameNS('http://www.sitemaps.org/schemas/sitemap/0.9', 'loc'),
        (el) => el.textContent,
      );
    },
    await read('sitemap.xml'),
  );
  assert.deepEqual(urls.sort(), [
    'https://sreda.win/',
    'https://sreda.win/dispatcher',
    'https://sreda.win/en/',
    'https://sreda.win/en/dispatcher',
  ]);
});

async function open(t, width = 1280, product = false) {
  const page = await browser.newPage({ viewport: { width, height: 900 }, reducedMotion: 'reduce' });
  t.after(() => page.close());
  page.setDefaultTimeout(4000);
  await page.goto(address('ru', product));
  return page;
}

test('Both languages offer the published ZIP, installer and checksums', async (t) => {
  const page = await open(t, 1280, true);
  for (const [lang, zip, setup, notice] of [
    ['ru', 'Скачать для Windows', 'Скачать установщик', 'без цифровой подписи'],
    ['en', 'Download for Windows', 'Download installer', 'unsigned'],
  ]) {
    assert.equal(await page.locator('html').getAttribute('lang'), lang);
    const link = (name) => page.getByRole('link', { name, exact: true });
    assert.equal(await link(zip).getAttribute('href'), releases + 'Dispatcher-windows-x64.zip');
    assert.equal(await link(setup).getAttribute('href'), releases + 'Dispatcher-Setup.exe');
    assert.equal(
      await page.getByRole('link', { name: /SHA-256/ }).getAttribute('href'),
      releases + 'SHA256SUMS.txt',
    );
    assert.ok((await page.locator('body').innerText()).includes(notice));
    if (lang === 'ru') await page.getByRole('link', { name: 'English' }).click();
  }
});

test('The demo plays on demand, stops on Escape and returns keyboard focus', async (t) => {
  const page = await open(t, 1280, true);
  const control = page.getByRole('link', { name: 'Смотреть демо' });
  assert.equal(await control.count(), 1);
  await control.focus();
  await page.keyboard.press('Enter');
  const dialog = page.getByRole('dialog');
  await dialog.waitFor();
  await page.waitForFunction(() => document.querySelector('video')?.currentTime > 0);
  const video = dialog.locator('video');
  assert.equal(await video.evaluate((v) => v.controls && v.videoWidth > 0 && !v.paused), true);
  await page.keyboard.press('Escape');
  await dialog.waitFor({ state: 'hidden' });
  // The dialog close event runs after the browser hides it.
  await page.waitForFunction(() => document.querySelector('video').paused);
  assert.equal(await control.evaluate((c) => c === document.activeElement), true);
});

test('Mobile navigation, feature previews and the FAQ stay usable without page overflow', async (t) => {
  const page = await open(t, 360, true);
  const menu = page.getByRole('button', { name: 'Меню' });
  assert.equal(await menu.count(), 1);
  await menu.focus();
  await page.keyboard.press('Enter');
  assert.equal(await page.evaluate(() => document.activeElement.textContent.trim()), 'Возможности');
  await page.keyboard.press('Escape');
  assert.equal(await menu.evaluate((button) => button === document.activeElement), true);
  await menu.click();
  await page.getByRole('navigation').getByRole('link', { name: 'Возможности' }).click();
  assert.equal(await menu.getAttribute('aria-expanded'), 'false');
  await page.getByRole('button', { name: /История нагрузки/ }).click();
  const zoom = page.getByRole('link', { name: /Увеличить/ });
  assert.match(await zoom.getAttribute('href'), /history-ru\.png$/);
  await zoom.click();
  const viewer = page.getByRole('dialog');
  await viewer.getByRole('img').waitFor();
  assert.match(await viewer.innerText(), /влево или вправо/);
  const beforeScroll = await viewer.getByRole('img').boundingBox();
  const box = await viewer.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.wheel(await viewer.evaluate((el) => el.scrollWidth), 0);
  await page.waitForFunction(() => {
    const viewer = document.querySelector('dialog[open]');
    return viewer.scrollLeft + viewer.clientWidth >= viewer.scrollWidth - 1;
  });
  const afterScroll = await viewer.getByRole('img').boundingBox();
  assert.ok(afterScroll.x < beforeScroll.x && afterScroll.x + afterScroll.width <= box.x + box.width + 1);
  const close = await viewer.getByRole('button', { name: 'Закрыть' }).boundingBox();
  assert.ok(close.x >= box.x && close.x + close.width <= box.x + box.width);
  await page.keyboard.press('Escape');
  await page.locator('summary').first().click();
  assert.ok(await page.locator('details[open]').first().isVisible());
  for (const width of [360, 390, 768, 1440]) {
    await page.setViewportSize({ width, height: 900 });
    const dimensions = await page.evaluate(async () => {
      await document.fonts.ready;
      return [document.documentElement.scrollWidth, innerWidth];
    });
    assert.equal(dimensions[0], dimensions[1]);
  }
});
