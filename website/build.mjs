import { mkdirSync, copyFileSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';

const here = fileURLToPath(new URL('.', import.meta.url));
const out = join(here, '..', 'target', 'website', 'public');
const repo = 'https://github.com/xbadmojox/Dispatcher';
const version = '0.2.4';
const download = repo + '/releases/download/v' + version + '/';
const icons = JSON.parse(readFileSync(join(here, 'icons.json'), 'utf8'));
const marks = new Set(['sreda', 'logo', 'folder', 'gear', 'taskbar']);

function icon(name, size = 20) {
  const shape =
    marks.has(name) || ['github', 'windows'].includes(name)
      ? 'fill="currentColor"'
      : 'fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"';
  return `<svg aria-hidden="true" width="${size}" height="${size}" viewBox="0 0 ${marks.has(name) ? '32 32' : '24 24'}" ${shape}>${icons[name]}</svg>`;
}

const assets = [
  'demo-en.mp4',
  'demo-ru.mp4',
  'history-ru.png',
  'performance-ru.png',
  'inter-cyrillic.woff2',
  'inter-latin.woff2',
  'LICENSE-Inter.txt',
  'left.svg',
  'right.svg',
  'suite.svg',
  'sreda-ru.png',
  'sreda-en.png',
];
const screenshots = [
  ['preview.png', 'processes-ru.png'],
  ['processes.png', 'processes-en.png'],
  ['history.png', 'history-en.png'],
  ['performance.png', 'performance-en.png'],
];
const files = ['style.css', 'site.js', 'dispatcher.js'];

// Refuse a mixed output folder without deleting someone else's files.
function prepare(dir, allowed, subdirs = []) {
  mkdirSync(dir, { recursive: true });
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (entry.isFile() && allowed.includes(entry.name)) continue;
    if (entry.isDirectory() && subdirs.includes(entry.name)) continue;
    throw Error('Unexpected build output: ' + join(dir, entry.name));
  }
}
prepare(out, ['index.html', 'dispatcher.html', 'sitemap.xml', 'robots.txt', ...files], ['assets', 'en']);
prepare(join(out, 'en'), ['index.html', 'dispatcher.html']);
prepare(join(out, 'assets'), [...assets, 'logo.svg', ...screenshots.map(([, name]) => name)]);
for (const name of assets) {
  copyFileSync(join(here, 'assets', name), join(out, 'assets', name));
}
for (const [file, name] of screenshots) {
  copyFileSync(join(here, '..', 'design', file), join(out, 'assets', name));
}
for (const file of files) {
  copyFileSync(join(here, file), join(out, file));
}
writeFileSync(
  join(out, 'assets', 'logo.svg'),
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">${icons.sreda}</svg>`,
);

const origin = 'https://sreda.win/';
const routes = {
  home: { ru: origin, en: origin + 'en/' },
  dispatcher: { ru: origin + 'dispatcher', en: origin + 'en/dispatcher' },
};
const sitemap = `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${Object.values(routes)
  .flatMap(Object.values)
  .map((url) => `  <url><loc>${url}</loc></url>`)
  .join('\n')}
</urlset>
`;
writeFileSync(join(out, 'sitemap.xml'), sitemap);
writeFileSync(join(out, 'robots.txt'), `User-agent: *\nAllow: /\n\nSitemap: ${origin}sitemap.xml\n`);

for (const lang of Object.keys(routes.home)) {
  const ru = lang === 'ru';
  const t = (a, b) => (ru ? a : b);
  const root = ru ? './' : '../';
  const guide = repo + '/blob/main/README.' + lang + '.md';
  const app = root + 'assets/';
  const productTitle = t(
    'Dispatcher — диспетчер задач для Windows 11 с историей нагрузки | Sreda',
    'Dispatcher — Windows 11 Task Manager with Usage History | Sreda',
  );
  const productDescription = t(
    'Dispatcher от Sreda — бесплатная альтернатива диспетчеру задач Windows 11. Смотрите нагрузку на ЦП, память, диск и сеть. Со службой доступна история до 30 дней.',
    'Dispatcher by Sreda is a free Windows 11 Task Manager alternative. Monitor CPU, memory, disk and network usage. Install the service for up to 30 days of history.',
  );
  const screens = [
    [
      'list',
      'processes',
      t('Процессы', 'Processes'),
      t(
        'Отсортируйте приложения по нагрузке на ЦП, память, диск или сеть. Раскройте группу, чтобы увидеть каждый процесс.',
        'Sort apps by CPU, memory, disk or network usage. Expand a group to inspect individual processes.',
      ),
      t('Процессы, отсортированные по загрузке ЦП', 'Processes sorted by CPU usage'),
    ],
    [
      'activity',
      'performance',
      t('Производительность', 'Performance'),
      t(
        'Следите за графиками в реальном времени. Поставьте обновление на паузу, чтобы рассмотреть скачок нагрузки.',
        'Follow live graphs. Pause updates to get a closer look at a spike in resource usage.',
      ),
      t(
        'График загрузки процессора и показания памяти, диска и сети',
        'Live CPU graph with memory, disk and network readings',
      ),
    ],
    [
      'history',
      'history',
      t('История нагрузки', 'Usage history'),
      t(
        'Найдите приложение в журнале, даже если его уже закрыли. Сравните среднюю и пиковую нагрузку за период до 30 дней.',
        'Find a recorded app even after it closes. Compare average and peak usage over a period of up to 30 days.',
      ),
      t('Средняя и пиковая нагрузка Firefox за 30 дней', 'Average and peak Firefox CPU usage over 30 days'),
    ],
  ];
  const questions = [
    [
      t('Обязательно заменять диспетчер задач Windows?', 'Do I have to replace Windows Task Manager?'),
      t(
        'Нет. ZIP и команда <code>install</code> сохраняют текущее действие Ctrl+Shift+Esc. Команда <code>replace</code> назначает Dispatcher, а <code>restore</code> возвращает диспетчер Windows.',
        'No. The ZIP and the <code>install</code> command keep your current Ctrl+Shift+Esc behavior. Use <code>replace</code> to assign Dispatcher or <code>restore</code> to switch back to Windows Task Manager.',
      ),
    ],
    [
      t('Можно увидеть нагрузку за вчера?', 'Can I see what happened yesterday?'),
      t(
        'Да, если служба уже записывала данные. Откройте «Аналитика» → «Топ приложений» и выберите период. По умолчанию журнал хранит последние сутки. В параметрах можно выбрать 7 или 30 дней. До установки службы данные не собираются.',
        'Yes, if recording was already enabled. Open Analytics → Top apps and choose a time range. The service keeps one day by default. Choose 7 or 30 days in Settings. It cannot reconstruct activity from before installation.',
      ),
    ],
    [
      t('Где хранится журнал?', 'Where is my history stored?'),
      t(
        'На вашем компьютере. Служба записывает имена EXE и показатели нагрузки для всех сеансов Windows. Пути к файлам, команды и содержимое сетевого трафика в журнал не попадают.',
        'On your PC. The service records executable names and resource usage across all Windows sessions. The log excludes file paths, commands and network traffic contents.',
      ),
    ],
    [
      t('Как сменить язык?', 'How do I change the language?'),
      t(
        'Dispatcher учитывает язык интерфейса Windows. Выберите «Параметры» → «Язык интерфейса». Если приложение открылось на английском, выберите Settings → Language → Русский.',
        'Dispatcher follows the Windows display language when a translation is available. Use Settings → Language to save a choice. From Russian, select Параметры → Язык интерфейса → English.',
      ),
    ],
    [
      t('Как обновить установленную версию?', 'How do I update Dispatcher?'),
      t(
        'Выберите «Параметры» → «Проверить обновления». Для переносимой версии распакуйте оба файла в новую папку. Если установлена служба, следуйте ',
        'Choose Settings → Check for updates. For a portable copy, extract both files to a new folder. For an installed copy, follow the ',
      ) +
        `<a href="${t(repo + '/blob/main/docs/windows-install.md#обновление', guide + '#updates-and-removal')}">${t('инструкции обновления', 'upgrade instructions')}</a>.`,
    ],
    [
      t('Какие ещё приложения войдут в Sreda?', 'What other apps are planned for Sreda?'),
      t(
        'Dispatcher — первое приложение Sreda для Windows. Дальше мы планируем выпустить Проводник, Настройки и панель задач с меню «Пуск» и поиском. Пока скачать можно только Dispatcher.',
        'Dispatcher is the first Windows app from Sreda. Next we plan to build a file explorer, settings and a taskbar with a Start menu and search. Only Dispatcher is available to download today.',
      ),
    ],
  ];
  const planned = [
    [
      'folder',
      t('Проводник', 'File Explorer'),
      t(
        'Работа с файлами и папками, поиск документов и переход между дисками.',
        'Manage files and folders, find documents and switch between drives.',
      ),
    ],
    [
      'gear',
      t('Настройки', 'Settings'),
      t(
        'Управление параметрами Windows и приложений Sreda в одном месте.',
        'Adjust Windows and Sreda app settings in one place.',
      ),
    ],
    [
      'taskbar',
      t('Панель задач', 'Taskbar'),
      t(
        'Меню «Пуск», поиск и быстрый доступ к закреплённым приложениям.',
        'Open the Start menu, search and launch pinned apps.',
      ),
    ],
  ];
  const labels = [t('Возможности', 'Features'), t('Установка', 'Installation'), t('Вопросы', 'FAQ')];
  const projectsLabel = t('Проекты Sreda', 'Sreda projects');
  function projectItems(inPicker) {
    const current = inPicker ? 'href="#dispatcher" aria-current="page"' : 'href="dispatcher"';
    const dispatcher = `<li><a class="project available" ${current}>${icon('logo', 34)}<span>Dispatcher <small>${t('Доступен', 'Available')}</small></span></a></li>`;
    const future = planned.map(([symbol, name]) => {
      const content = `${icon(symbol, 34)}<span>${name} <small>${t('В планах', 'Planned')}</small></span>`;
      return inPicker
        ? `<li><a class="project ${symbol}" href="./#plan-${symbol}">${content}</a></li>`
        : `<li><div class="project ${symbol}">${content}</div></li>`;
    });
    return [dispatcher, ...future].join('\n    ');
  }

  const homeBody = `  <ul id="projects" class="projects" aria-label="${projectsLabel}">
    ${projectItems(false)}
  </ul>
  <section class="suite">
    <div>
      <h1>Sreda <span>${t('для Windows', 'for Windows')}</span></h1>
      <p>${t('Набор приложений с открытым кодом для Windows&nbsp;11. Начните с Dispatcher — диспетчера задач с историей нагрузки.', 'Open-source apps for Windows&nbsp;11. Start with Dispatcher, a task manager that keeps a history of resource usage.')}</p>
      <a class="btn primary" href="dispatcher">${icon('logo', 20)}${t('Открыть Dispatcher', 'Explore Dispatcher')} ${icon('arrow', 17)}</a>
    </div>
    <img width="646" height="408" src="${app}suite.svg" alt="">
  </section>
  <section class="roadmap" id="plans">
    <h2>${t('Что дальше', 'What’s next')}</h2>
    <div class="future">
      ${planned.map(([symbol, name, detail]) => `<div id="plan-${symbol}"><h3>${icon(symbol, 26)}${name}</h3><p>${detail}</p></div>`).join('\n      ')}
    </div>
  </section>`;
  const productBody = `  <section class="hero" aria-labelledby="dispatcher">
    <div class="spot">
      <div class="copy">
        <a class="return" href="./#projects">${icon('arrow', 16)}${t('Все проекты Sreda', 'All Sreda projects')}</a>
        <div class="headline">
          <h1 id="dispatcher">Dispatcher</h1>
          <a class="hero-tag" href="${repo}/releases/tag/v${version}" aria-label="${t('Версия ', 'Version ')}${version}">v${version} ${icon('arrow', 12)}</a>
        </div>
        <p class="pitch">${t('Диспетчер задач для Windows 11', 'Task manager for Windows 11')}</p>
        <p class="lead">${t('Следите за процессами в реальном времени и узнайте, что замедляло компьютер вчера.', 'Monitor live processes and find out which apps slowed your PC down yesterday.')}</p>
        <div class="ctas">
          <a class="btn primary" href="${download}Dispatcher-windows-x64.zip">${icon('windows', 19)}${t('Скачать для Windows', 'Download for Windows')}</a>
          <a class="btn" id="demo" href="${app}demo-${lang}.mp4" aria-haspopup="dialog">${icon('play', 21)}${t('Смотреть демо', 'Watch demo')}</a>
        </div>
        <div class="meta">Windows 11 x64<i>·</i>ZIP, 4 ${t('МБ', 'MB')}<i>·</i>${t('Бесплатно', 'Free')}</div>
        <a class="record" href="#install">${t('Для записи истории нужен установщик', 'History recording requires the installer')} ${icon('arrow', 13)}</a>
      </div>
      <section id="features" aria-label="${labels[0]}">
        <a class="screen" href="${app}processes-${lang}.png" aria-label="${t('Увеличить снимок', 'Enlarge screenshot')}" aria-haspopup="dialog">
          <img src="${app}processes-${lang}.png" width="960" height="600" alt="${screens[0][4]}">
          <span class="expand">${icon('expand', 18)}</span>
        </a>
      </section>
    </div>
    <div class="features">
        ${screens
          .map(
            (
              [shape, file, title, text, alt],
              i,
            ) => `<button type="button" class="feature" data-src="${app}${file}-${lang}.png" data-alt="${alt}" aria-pressed="${i === 0}">
          <strong>${icon(shape, 22)}${title}</strong>
          <span>${text}</span>
        </button>`,
          )
          .join('\n        ')}
    </div>
  </section>

  <section class="section example">
    <h2>${t('Как узнать, что нагружало компьютер за последние сутки?', 'What slowed down your PC in the last 24 hours?')}</h2>
    <p>${t('Если <a href="#install">служба Dispatcher</a> уже работала, откройте <strong>«Аналитика» → «Топ приложений»</strong>. Выберите «1&nbsp;день» и проверьте, что самые высокие значения в столбце «ЦП» находятся сверху. В списке видны и те программы, которые вы уже закрыли.', 'If the <a href="#install">Dispatcher service</a> was running, open <strong>Analytics → Top apps</strong>. Select “1&nbsp;day” and make sure the highest CPU values are at the top. The list includes apps that have already closed.')}</p>
    <p>${t('Нажмите на имя программы, чтобы увидеть её график. Сравните пиковую и среднюю нагрузку, чтобы отличить короткий скачок от длительной работы. Так же можно проверить память, диск и сеть.', 'Select an app to see its graph. Compare average and peak usage to tell a brief spike from a sustained load. You can do the same for memory, disk and network activity.')}</p>
  </section>

  <section class="section" id="install">
    <h2>${t('Как установить Dispatcher', 'Install Dispatcher')}</h2>
    <div class="choices">
      <article>
        ${icon('archive', 28)}
        <h3>${t('Переносимая версия', 'Portable ZIP')}</h3>
        <p>${t('Для просмотра текущей нагрузки. Распакуйте оба файла в одну папку и запустите <code>dispecher.exe</code>.', 'For live monitoring. Extract both files into one folder and run <code>dispecher.exe</code>.')}</p>
        <a class="btn" href="${download}Dispatcher-windows-x64.zip">${icon('down', 18)}${t('Скачать ZIP', 'Download ZIP')}</a>
      </article>
      <article>
        ${icon('drive', 28)}
        <h3>${t('С записью истории', 'With history recording')}</h3>
        <p>${t('Служба ведёт журнал даже при закрытом окне. Для первой установки откройте PowerShell в папке загрузки и выполните команду.', 'The service records usage even with the window closed. For a new installation, run this command in PowerShell in the download folder.')}</p>
        <pre><code>.\\Dispatcher-Setup.exe install</code></pre>
        <a class="btn primary" href="${download}Dispatcher-Setup.exe">${icon('down', 18)}${t('Скачать установщик', 'Download installer')}</a>
      </article>
    </div>
    <p class="notice">${t('Версия ' + version + ' выпущена без цифровой подписи. Сверьте файлы с ', 'Version ' + version + ' is unsigned. Verify the files against the ')}<a href="${download}SHA256SUMS.txt">${t('контрольными суммами SHA-256', 'SHA-256 checksums')}</a>.</p>
  </section>

  <section class="section" id="faq">
    <h2>${t('Частые вопросы', 'Frequently asked questions')}</h2>
    ${questions.map(([question, answer]) => `<details><summary>${question}</summary><p>${answer}</p></details>`).join('\n    ')}
  </section>`;

  for (const [type, pages] of Object.entries(routes)) {
    const product = type === 'dispatcher';
    const title = product
      ? productTitle
      : t('Sreda — приложения с открытым кодом для Windows 11', 'Sreda — Open-source apps for Windows 11');
    const description = product
      ? productDescription
      : t(
          'Проекты Sreda для Windows 11. Попробуйте Dispatcher и узнайте о планах на Проводник, Настройки и панель задач с меню «Пуск».',
          'Explore Sreda apps for Windows 11. Try Dispatcher and see our plans for File Explorer, Settings and the taskbar with a Start menu.',
        );
    const brand = `<a class="brand" href="${product ? './' : '#top'}">${icon('sreda', 34)}Sreda</a>`;
    const headerBrand = product
      ? `<div class="switcher">
      ${brand}
      <button class="switch-trigger" aria-label="${projectsLabel}" aria-expanded="false" aria-controls="project-list"></button>
      <ul class="project-list" id="project-list" aria-label="${projectsLabel}" hidden>
        ${projectItems(true)}
      </ul>
    </div>`
      : brand;
    const nav = product
      ? [
          ['features', labels[0]],
          ['install', labels[1]],
          ['faq', labels[2]],
        ]
      : [
          ['projects', t('Проекты', 'Projects')],
          ['plans', t('В планах', 'Coming up')],
          ['support', t('Поддержать', 'Support')],
        ];
    const alternate = (ru ? 'en/' : '../') + (product ? 'dispatcher' : '');
    const html = `<!doctype html>
<html lang="${lang}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="theme-color" content="#0b0f14">
  <meta name="description" content="${description}">
  <title>${title}</title>
  <link rel="icon" href="${app}logo.svg" type="image/svg+xml">
  <link rel="canonical" href="${pages[lang]}">
  <link rel="alternate" hreflang="ru" href="${pages.ru}">
  <link rel="alternate" hreflang="en" href="${pages.en}">
  <link rel="alternate" hreflang="x-default" href="${pages.ru}">
  <meta property="og:type" content="website">
  <meta property="og:site_name" content="Sreda">
  <meta property="og:title" content="${title}">
  <meta property="og:description" content="${description}">
  <meta property="og:url" content="${pages[lang]}">
  <meta property="og:image" content="${origin}assets/${product ? 'processes' : 'sreda'}-${lang}.png">
  <meta property="og:image:alt" content="${product ? screens[0][4] : title}">
  <script type="application/ld+json">${JSON.stringify({
    '@context': 'https://schema.org',
    '@graph': [
      { '@type': 'WebSite', '@id': origin + '#website', name: 'Sreda', url: origin },
      {
        '@type': 'WebPage',
        isPartOf: { '@id': origin + '#website' },
        name: title,
        inLanguage: lang,
        description,
        url: pages[lang],
      },
    ],
  })}</script>
  <link rel="stylesheet" href="${root}style.css">
  <script defer src="${root}site.js"></script>
  ${product ? `<script defer src="${root}dispatcher.js"></script>` : ''}
</head>
<body id="top">
<header>
  <nav aria-label="${t('Основная навигация', 'Main navigation')}">
    ${headerBrand}
    <div class="links" id="links">
      ${nav.map(([id, text]) => `<a href="#${id}">${text}</a>`).join('\n      ')}
    </div>
    <div class="actions">
      <a class="lang" href="${alternate}" hreflang="${t('en', 'ru')}" aria-label="${t('English', 'Русский')}">${icon('globe', 17)} ${t('EN', 'RU')}</a>
      <a class="btn gh" href="${repo}" aria-label="GitHub">${icon('github', 18)}<span>GitHub</span>${icon('arrow', 14)}</a>
      <button class="menu" aria-label="${t('Меню', 'Menu')}" aria-controls="links" aria-expanded="false">${icon('menu', 24)}${icon('close', 24)}</button>
    </div>
  </nav>
</header>
<main>
${product ? productBody : homeBody}

  <section id="support" class="support" aria-labelledby="support-title">
    <svg class="spark" aria-hidden="true" width="64" height="64" viewBox="0 0 64 64"><defs><linearGradient id="gold" x2=".25" y2="1"><stop stop-color="#fff5be"/><stop offset=".54" stop-color="#ffce63"/><stop offset="1" stop-color="#ee9445"/></linearGradient></defs><path fill="url(#gold)" d="M27 10q2-4 4.5 0l6.3 13 14 2q5 .7 1.7 4.2l-10.2 10 2.4 14q.7 4.7-3.6 2.5L29 49l-12.8 6.7q-4.3 2-3.6-2.6l2.4-14-10.2-10Q1.5 25.7 6 25l14.4-2Z"/><path fill="#fff3ba" d="m51 3 2.2 6.8L60 12l-6.8 2.2L51 21l-2.2-6.8L42 12l6.8-2.2zM9 10l1 3 3 1-3 1-1 3-1-3-3-1 3-1zm46 32 1.6 4.4L61 48l-4.4 1.6L55 54l-1.6-4.4L49 48l4.4-1.6z"/></svg>
    <div>
      <h2 id="support-title">${t('Dispatcher пригодился?', 'Enjoying Dispatcher?')}</h2>
      <p>${t('Звезда на GitHub поможет другим найти проект.', 'A star on GitHub helps others find the project.')}</p>
    </div>
    <a class="btn primary" href="${repo}">${icon('github', 18)}${t('Поставить звезду на GitHub', 'Star on GitHub')}${icon('arrow', 14)}</a>
  </section>
</main>
<footer>
  <div>
    ${brand}
    <div class="foot">
      <a href="${guide}">${t('Руководство', 'Guide')}</a>
      <a href="${repo}/blob/main/ROADMAP.md">${t('План развития', 'Roadmap')}</a>
      <a href="${repo}/blob/main/LICENSE">GPL-3.0</a>
      <a href="${repo}">GitHub ${icon('arrow', 13)}</a>
    </div>
  </div>
</footer>
${
  product
    ? `<dialog id="viewer" aria-labelledby="viewer-label">
  <div class="bar"><span id="viewer-label">Dispatcher · ${t('Данные для примера', 'Sample data')}<small>${t('↔ Проведите влево или вправо', '↔ Swipe left or right')}</small></span>
    <form method="dialog"><button autofocus aria-label="${t('Закрыть', 'Close')}">${icon('close', 22)}</button></form>
  </div>
  <video controls playsinline preload="none" aria-label="${t('Демонстрация Dispatcher', 'Dispatcher demo')}"></video>
  <img alt="" hidden>
</dialog>`
    : ''
}
</body>
</html>
`;
    writeFileSync(join(out, ru ? '' : 'en', product ? 'dispatcher.html' : 'index.html'), html);
  }
}
