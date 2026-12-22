# Варианты экрана «Процессы»

Три самостоятельных макета для выбора направления. Данные и графики демонстрационные. Реализация текущей версии описана в [дизайн-системе](../README.md).

1. [Графит](01-graphite.png) · Вкладки слева. Над таблицей показана общая нагрузка на систему.
2. [Фарфор](02-porcelain.png) · Вкладки сверху. Справа видны графики выбранного приложения.
3. [Янтарь](03-amber.png) · Вкладки сверху. Таблица занимает всю ширину, в ячейках видны полосы загрузки.

## Запросы для генерации

Встроенный imagegen. Каждый запрос состоит из общего описания и одного из трёх вариантов ниже.

### Общее описание

```text
Use case: ui-mockup. Make ONE high fidelity polished Russian-language Windows desktop task manager concept screenshot. Native app named “Dispecher”, open on the Processes page. Landscape 16:10, 1600×1000, full-bleed rectangular pixel-perfect screenshot. Straight-on, flush to image edges. No monitor, no desktop wallpaper outside the window, no outer border or margin, no watermark, no marketing or explanation. No mouse cursor. Small Windows minimize, maximize, close buttons top right. This is a working tool, with excellent Cyrillic typesetting in Segoe UI or Inter, crisp readable text, efficient measured spacing, unambiguous active states. Precise hierarchy. All copy in Russian except brand names.
Exact six primary navigation labels IN ORDER: "Процессы", "Производительность", "Журнал приложений", "Автозагрузка приложений", "Сведения", "Службы". All six are visible exactly once in the navigation. Absolutely NO Users or “Пользователи” tab. Separate gear for settings. Search with magnifier and placeholder "Поиск по имени, издателю или PID".
System totals: ЦП 15%, Память 19%, Диск 3%, Сеть 0,8 Мбит/с. Table columns in strict order: "Имя", "Состояние", "ЦП", "Память", "Диск", "Сеть". Group labels “Приложения (6)” and “Фоновые процессы (66)”. Each row has a tidy recognizable small colored application icon, its name and neatly aligned values. Status cells are mostly blank with two small green outlined leaf icons. Exactly six primary rows in order with the following metrics (CPU, memory, disk, network) using Russian decimal commas.
ChatGPT (19) | 0,2% | 967,9 МБ | 0,3 МБ/с | —
Discold | 0,2% | 21,4 МБ | 0 МБ/с | —
Firefox (19) | 4,2% | 1 563 МБ | 0,1 МБ/с | —
Steam Client WebHelper (8) | 0,2% | 586,5 МБ | 0 МБ/с | —
Dispecher | 0,2% | 94,4 МБ | 0,4 МБ/с | —
Проводник | 0% | 169 МБ | 0,1 МБ/с | —
Firefox selected. For Discold use a dark blue squircle with a cyan pulse line. Below the background processes group heading show several realistic background rows from this list, enough to fill the screen to bottom edge, with subtle small generic system icons and realistic zero or low CPU and disk, modest memory and long dashes for unavailable per-process network. “AdjustService”, “Agent.exe”, “ApCent”, “CTF-загрузчик”, “dllhost”, “GameInput”, “Gaming Services”, “Host Process”. All text clean, correct Russian spelling, no placeholder nonsense. Do not copy the default Windows design. Create a compelling highly finished design according to the particular direction BELOW.
```

### 1. Графит

```text
DIRECTION 1. Dark graphite with fine mint / eucalyptus accents, a beautifully crafted modern desktop utility. A clear LEFT navigation sidebar about 19% wide on a slightly lighter charcoal surface. Show all six navigation labels stacked, each with a fine, consistent outline icon. Subtle mint active icon, a short vertical mint bar and restrained filled highlight for Процессы. Pin Параметры with a cog at bottom left. NO top navigation tabs. Give the app a mint pulse signature beside “Dispecher” at top left. Main area has a confident left aligned heading Процессы and right-aligned search and + Новая задача in mint. Above the table place ONE shallow, seamless strip divided in four sections, each with a label, prominent numeric value and a small but beautifully nuanced recent activity line chart with delicate translucent area fill, mint, lilac, apricot, and cool blue. Four DIFFERENT believable sparklines, subtle grid. The process table is the main event. Fill full width under these indicators with all six columns, delicate row separators, clean dark gray background, subtly lit even darker headers, tiny chevrons, sophisticated neat numeric typography. Narrow mint selection highlight on Firefox. Polished, quiet and restrained. Never neon, no background artwork. No right sidebar.
```

### 2. Фарфор

```text
DIRECTION 2. Bright premium Windows desktop utility, a light porcelain white canvas, dark ink type, icy grey surfaces, restrained cobalt blue selected indicators. Make this look like a real native application with meticulous alignment and lots of visual clarity. Put branding “Dispecher” and a tiny cobalt pulse logo at top left, search field and window controls in title bar. The SIX PRIMARY TABS must be at the TOP as a single HORIZONTAL ROW across the window, with a neat blue UNDERLINE on Процессы. Small outlined icons beside labels. Параметры is a separate gear aligned far right. NO LEFT SIDEBAR. Under the tabs, create a process table on the left, taking about 74% width, and on the RIGHT a calm very light cool grey docked inspector pane for the selected Firefox process taking 26%, separated with one fine vertical hairline. Table with clean white rows, a powder blue selection highlight on Firefox and a 2px cobalt selection mark. Incorporate the four system totals into a compact two-line header above their corresponding resource columns. Place '+ Новая задача' above table, small blue button. Inspector header has a crisp Firefox icon, Firefox, and “19 процессов”. Below show a large, elegant cobalt blue filled line chart of its CPU activity with a realistic fluctuating trace, delicate grid, label “ЦП”, “4,2%”, then a violet memory chart labelled “Память”, “1 563 МБ”. At bottom an outlined destructive button “Завершить задачу” with muted red text. Keep all typography highly legible and native. No detached cards, no left rail, no oversized header.
```

### 3. Янтарь

```text
DIRECTION 3. Dense, elegant professional performance monitor on a warm near-black canvas. Tiny vivid golden orange accent and warm ivory type. Sophisticated precision and legibility, technical aesthetic, NO neon, restrained amber only. NO SIDEBARS at either side. Title bar with a tiny abstract three-bar amber logo and “Dispecher” on left, a centered flat charcoal search field, window controls right. Six navigation tabs must be a SINGLE HORIZONTAL TAB BAR across the TOP just under the title bar: dark neutral band, “Процессы” clearly active with a compact pale amber filled rounded rectangle and black text, five inactive tabs with off-white text, Параметры as a separate cog aligned far right. No duplicated labels. Make the process table span the ENTIRE width edge to edge with small margins. One tiny toolbar, with a subtle small outlined '+ Новая задача' and a disabled 'Завершить задачу'. System totals as medium bold off-white tabular figures and tiny amber sparkline traces precisely aligned above the columns in an integrated table header. No standalone top cards. Dense rows with fine subtle separators, charcoal section labels and disclosure arrows, aligned monospaced numerals, native bright app icons. A key design detail: extremely thin horizontal amber load bars of varying realistic lengths inside CPU and memory cells, next to the right-aligned figures. Entire selected Firefox row a subtle low-contrast ochre grey with brighter amber selection stripe. Show enough rows to feel like a real compact complete technical utility. Thin bottom status bar with a small live indicator and “Обновление каждую секунду”.
```
