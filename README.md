# Dispatcher

**Диспетчер задач для Windows 11 x64.** Показывает, какие приложения загружают процессор, занимают память и используют сеть. Раскройте группу, чтобы увидеть расход ресурсов по каждому PID или завершить только зависший процесс. Данные обрабатываются на вашем компьютере.

[**Скачать установщик**](https://github.com/xbadmojox/Dispatcher/releases/latest/download/Dispatcher-Setup.exe) · [**Переносимый ZIP**](https://github.com/xbadmojox/Dispatcher/releases/latest/download/Dispatcher-windows-x64.zip) · [Как вернуть диспетчер Windows](#как-вернуть-диспетчер-windows) · [English quick start](#english-quick-start) · [GPLv3](LICENSE)

**По умолчанию Dispecher устанавливается отдельно.** Если сейчас по `Ctrl+Shift+Esc` открывается штатный диспетчер, после обычной установки он продолжит открываться.

Откройте PowerShell в папке с установщиком и выберите **одну** команду.

| Что хотите сделать | Команда PowerShell |
| --- | --- |
| [Установить без замены](#установка-без-замены) | `.\Dispatcher-Setup.exe install` |
| [Открывать Dispecher по Ctrl+Shift+Esc](#как-заменить-диспетчер-задач-windows) | `.\Dispatcher-Setup.exe replace` |
| [Вернуть штатный диспетчер Windows](#как-вернуть-диспетчер-windows) | `.\Dispatcher-Setup.exe restore` |
| Проверить, какой диспетчер выбран | `.\Dispatcher-Setup.exe status` |

Чтобы попробовать программу без установки, [распакуйте ZIP](#быстрый-запуск-из-zip).

![Вкладка «Процессы» с меню группы Microsoft Edge и скоростью сети по приложениям](design/preview.png)

*Версия 0.2.0 с демонстрационными данными. У Microsoft Edge девять процессов, вместе они используют 9,7 Мбит/с.*

## Быстрый запуск из ZIP

1. Скачайте [Dispatcher-windows-x64.zip](https://github.com/xbadmojox/Dispatcher/releases/latest/download/Dispatcher-windows-x64.zip) из последнего выпуска.
2. Распакуйте **оба файла в одну папку**. В `dispecher.exe` находится программа, в `localization.json` — переводы.
3. Откройте `dispecher.exe`. Если нужен английский, выберите **Параметры → Язык интерфейса → English**.

Для запуска нужны Windows 11 x64 и графический драйвер с поддержкой OpenGL. Установщик и Rust не требуются. Программа работает с правами текущего пользователя.

Если программа сообщает об ошибке чтения `localization.json`, восстановите этот файл из архива той же версии. Перед обновлением сохраните собственные переводы.

## Установка без замены

Скачайте [Dispatcher-Setup.exe](https://github.com/xbadmojox/Dispatcher/releases/latest/download/Dispatcher-Setup.exe). Приложение и переводы уже внутри. В папке загрузки щёлкните правой кнопкой по свободному месту, выберите **«Открыть в терминале»** и выполните в PowerShell одну команду.

```powershell
.\Dispatcher-Setup.exe install
```

Подтвердите запрос Windows для записи в Program Files. Запускайте программу через `C:\Program Files\Dispecher\dispecher.exe`. Можно закрепить её на панели задач.

**Команда сохраняет текущий выбор диспетчера.** Если вы уже включили замену, для её отмены используйте `restore`. Установка поверх другой версии или изменённого словаря остановится, чтобы сохранить ваши файлы. [Как обновить приложение](docs/windows-install.md#обновление).

[Сведения о цифровой подписи](#code-signing-policy). Сравнить контрольную сумму с [SHA256SUMS.txt](https://github.com/xbadmojox/Dispatcher/releases/latest/download/SHA256SUMS.txt) можно командой `Get-FileHash .\Dispatcher-Setup.exe -Algorithm SHA256`.

## Как заменить диспетчер задач Windows

Только если хотите открывать Dispecher вместо стандартного диспетчера, выполните эту команду. Она работает и на чистой системе, и после обычной установки.

```powershell
.\Dispatcher-Setup.exe replace
```

> [!IMPORTANT]
> Замена действует **для всех пользователей компьютера** и требует прав администратора. Утилита проверяет оба файла, затем меняет настройку запуска в реестре. Системный файл `Taskmgr.exe` остаётся на месте. При чужой команде запуска или фильтрах утилита откажется менять настройку.

### Как проверить

Нажмите **Ctrl+Shift+Esc**, откройте «Производительность» и сверните окно. Нажмите сочетание ещё раз. Восстановится то же окно с выбранной вкладкой и прежним PID. В одном сеансе Windows на одну папку установки приходится одно окно. Переносимая копия в другой папке запускается отдельно.

| Способ запуска | Проверка на Windows 11 Pro x64, сборка 26300 |
| --- | --- |
| `Ctrl+Shift+Esc` | Первый вызов открыл Dispecher, повторный восстановил свёрнутое окно |
| `Ctrl+Alt+Del` → «Диспетчер задач» | Запуск подтверждён вручную на защищённом экране |
| `Win+R` → `taskmgr` | Открылось существующее окно |
| Ярлыки «Пуска» и меню `Win+X` | Оба системных ярлыка проверены прямым запуском |
| `taskmgr.exe` из `System32` и `SysWOW64` | Оба вызова вернули прежнее окно |
| Правый щелчок по панели задач → «Диспетчер задач» | Отдельно не проверено |

Чтобы узнать, какой диспетчер выбран, выполните команду ниже. Если выбран Dispecher, утилита также сравнит установленные файлы с файлами своего выпуска.

```powershell
.\Dispatcher-Setup.exe status
```

## Как вернуть диспетчер Windows

Если вы включили замену, откройте PowerShell в папке с [Dispatcher-Setup.exe](https://github.com/xbadmojox/Dispatcher/releases/latest/download/Dispatcher-Setup.exe). Для отмены не требуется заново устанавливать приложение. Команда работает даже при отсутствии `dispecher.exe`.

```powershell
.\Dispatcher-Setup.exe restore
```

1. Подтвердите запрос Windows. Штатный запуск вернётся для всех пользователей компьютера.
2. Нажмите `Ctrl+Shift+Esc` или `Win+R` → `taskmgr`. Должен открыться **Диспетчер задач Windows**.
3. Dispecher можно по-прежнему запускать из `C:\Program Files\Dispecher\dispecher.exe`. Файлы и выбранный язык сохраняются. Если хотите удалить или переместить приложение, сначала убедитесь, что штатный диспетчер открывается.

<details>
<summary>Что меняется в реестре и как отменить замену вручную</summary>

Утилита задаёт строковый параметр `Debugger` типа `REG_SZ` в следующем разделе реестра.

```text
HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe
```

Точное значение с кавычками — `"C:\Program Files\Dispecher\dispecher.exe"`.

Если установщика больше нет, нажмите `Win+R`, введите `regedit` и подтвердите запрос Windows. Откройте указанный раздел и сохраните его через **Файл → Экспорт → Выбранная ветвь**. При другой команде или наличии фильтров остановитесь и выясните, кто их настроил. Только при точном совпадении значения и отсутствии фильтров удалите **один параметр** `Debugger`. Сохраните сам раздел и остальные параметры. Проверьте запуск через `Win+R` → `taskmgr`.

</details>

При прерывании записи файлы остаются в папке для ручной проверки. [Подробно об установке вручную, обновлении и восстановлении](docs/windows-install.md).

## Что можно сделать

| Вкладка | Возможности |
| --- | --- |
| **Процессы** | Найти приложение по имени, издателю или PID. Отсортировать строки по ЦП, памяти, диску или сети и раскрыть группу до отдельных процессов. Компоненты Windows вынесены в свой раздел. |
| **Производительность** | Посмотреть последние 60 измерений загрузки ЦП, занятой памяти, активности диска и сетевого трафика. |
| **Журнал приложений** | Сравнить процессорное время, объёмы чтения и записи с момента запуска Dispecher. |
| **Автозагрузка приложений** | Проверить записи реестра Run, папки автозагрузки компьютера и пользователя, состояние запуска. |
| **Сведения** | Найти исполняемый файл, PID и издателя, перейти к связанным службам. |
| **Службы** | Посмотреть имя, описание, состояние и PID службы. |

В **«Параметрах»** можно закрепить окно поверх остальных, выбрать частоту обновления или поставить сбор данных на паузу. В верхней панели кнопка **«Новая задача»** запускает выбранный файл `.exe`.

## Как найти приложение, которое использует сеть

На вкладке **Процессы** нажмите заголовок **Сеть**. В каждом разделе сверху окажутся самые активные приложения. Раскройте группу стрелкой слева, чтобы увидеть скорость приёма и передачи отдельных процессов.

| Что видно | Что это значит |
| --- | --- |
| `9,7 Мбит/с` | Суммарная скорость приёма и передачи между двумя замерами |
| `0 Мбит/с` | За этот интервал трафика не было |
| `—` | Нужен ещё один замер или Windows ограничила доступ к счётчику |

У группы складываются скорости процессов, которые попали в результаты поиска и для которых есть данные. Верхний график отражает трафик всех сетевых интерфейсов, поэтому сумма видимых строк может с ним не совпадать.

## Язык интерфейса

Откройте **Параметры → Язык интерфейса** и выберите **Русский** или **English**. Язык меняется сразу, даже на паузе. При первом запуске выбран русский. Код выбранного языка хранится в `%LOCALAPPDATA%\Dispecher\language.txt`. Имена программ, описания служб и системные элементы диалогов Windows остаются на языке источника.

### Как добавить перевод без пересборки

Откройте [localization.json](localization.json) из папки с программой. Добавьте в массив `languages` новый объект, отделив его запятой от предыдущего. Этот пример добавляет немецкий язык и переводит две надписи.

```json
{
  "id": "de",
  "name": "Deutsch",
  "strings": {
    "language": "Sprache",
    "new_task": "Neue Aufgabe"
  }
}
```

Сохраните файл в UTF-8 и перезапустите приложение. В списке появится **Deutsch**. Для каждого языка нужен уникальный `id`. Не удаляйте полный словарь `en`, из него берутся пропущенные строки. Для полного перевода скопируйте его поля, сохранив порядок и длину массивов, а также подстановки `{pid}`, `{count}` и `{code}`. Перед заменой файла при обновлении сохраните свои переводы.

## English quick start

1. [Download the Windows x64 ZIP](https://github.com/xbadmojox/Dispatcher/releases/latest/download/Dispatcher-windows-x64.zip). Extract **both** `dispecher.exe` and `localization.json` into the same folder.
2. Run `dispecher.exe`. Open **Параметры** in the top right and select **English** from the first dropdown. The app remembers your choice.
3. Click **Network** on the **Processes** tab to sort by traffic. Expand an app to see each process. A dash means the app needs another sample or Windows denied access to the counter.

[Setup for Windows x64](https://github.com/xbadmojox/Dispatcher/releases/latest/download/Dispatcher-Setup.exe) supports a standalone installation. Open PowerShell in the download folder and choose one command.

- `.\Dispatcher-Setup.exe install` installs the app in `C:\Program Files\Dispecher` and keeps the current Task Manager selection. Launch `dispecher.exe` from that folder.
- `.\Dispatcher-Setup.exe replace` installs the app and makes it the default for **Ctrl+Shift+Esc** for all users.
- `.\Dispatcher-Setup.exe restore` brings back Windows Task Manager for all users and keeps your app files. Use this **before moving or deleting** an active replacement.
- `.\Dispatcher-Setup.exe status` shows the current selection.

Windows may request administrator approval. The setup utility prints messages in Russian.

![Settings with English selected in the language dropdown](design/language.png)

Right-click a process to open its file location, copy its PID or end the task. Ending a group closes all matching processes and can cause loss of unsaved work.

## Если приложение зависло

1. На вкладке **«Процессы»** найдите программу. Стрелка слева раскрывает группу. Выберите строку с конкретным PID, если нужно завершить один экземпляр.
2. Щёлкните строку правой кнопкой и выберите **«Завершить задачу»**. Та же команда есть на панели и вызывается клавишей Delete.
3. Проверьте имя файла и список PID. Подтвердите завершение или нажмите Esc для отмены.

> **Завершение принудительное.** Несохранённые данные могут быть потеряны. Если выбрана группа, команда относится ко всем её экземплярам, попавшим в результаты поиска. Программа сверяет PID и точное время запуска каждого экземпляра. Критические процессы и сам Dispecher защищены. Windows может отказать в доступе.

В меню правой кнопки также можно переключиться на окно приложения, скопировать PID, открыть расположение файла или его свойства. Для группы команда **«Перейти к сведениям»** выбирает первый экземпляр с приоритетом процесса с окном.

| Клавиши | Действие |
| --- | --- |
| Ctrl + F | Перейти к поиску в таблице |
| F5 | Обновить данные один раз, в том числе на паузе |
| Delete | Открыть подтверждение для выделенной строки |
| Esc | Отменить завершение, закрыть меню или очистить поиск |

## Особенности работы

- Флажок **«Только Windows»** скрывает приложения и сторонние фоновые процессы. Категория определяется по расположению файла, издателю и известным системным именам. Для защищённых и нестандартных компонентов возможны ошибки классификации.
- Группа объединяет экземпляры одного исполняемого файла. Дочерние процессы с другими файлами в неё не входят. Если во время остановки возникнет ошибка, часть группы может успеть завершиться.
- Столбец «Диск» учитывает весь ввод-вывод процесса. Верхняя панель показывает активность физических дисков.
- Журнал сбрасывается при закрытии. Автозагрузка и службы доступны для просмотра. Вкладки «Пользователи» нет.

## Сборка из исходников

Программа написана на Rust с интерфейсом на egui. Для сборки понадобятся стабильный Rust для MSVC с поддержкой редакции 2024, Visual Studio Build Tools с компонентами C++ и Windows SDK.

```powershell
git clone https://github.com/xbadmojox/Dispatcher.git
cd Dispatcher
cargo build --release --locked
.\target\release\dispecher.exe
```

Для сборки выпуска x64 со статической средой выполнения MSVC запустите команду ниже. В `target\dist` появятся архив `Dispatcher-windows-x64.zip`, автономный установщик `Dispatcher-Setup.exe` и контрольные суммы `SHA256SUMS.txt`. Скрипт собирает основное приложение, затем передаёт этот же EXE в отдельный проект [setup](setup) для встраивания. Сборка не меняет системные настройки.

```powershell
.\scripts\package.ps1
```

Для полной проверки установите компоненты Rust `rustfmt` и `clippy`, затем запустите сценарий в PowerShell.

```powershell
.\scripts\verify.ps1
```

Сценарий проверяет форматирование, запускает Clippy и тесты обоих проектов, собирает основное приложение. Тесты установки используют временную папку и отдельный тестовый раздел реестра текущего пользователя. [Интерактивная проверка одного окна](docs/windows-install.md#проверка-из-исходников) запускается отдельно. Обёртка `scripts/cargo.ps1` использует локальный Rust из `.tools`, если он установлен. Интеграционные тесты требуют работающую службу RpcSs. Для проверки завершения тесты создают отдельные процессы `findstr.exe`.

<details>
<summary>Снимки интерфейса для проверки</summary>

```powershell
.\scripts\cargo.ps1 build --locked --features screenshots
.\target\debug\dispecher.exe
.\target\debug\dispecher.exe --narrow
.\target\debug\dispecher.exe --minimum --english
.\scripts\cargo.ps1 build --locked
```

Режим `screenshots` сохраняет кадры своего окна с реальными названиями процессов в `target/ui/` и закрывается. Последняя команда возвращает обычную сборку.

</details>
## Code signing policy

[Как устроены подпись и проверка выпусков](docs/signing.md)

**Версия 0.2.2 и более ранние выпуски не подписаны.** Участие проекта в программе [SignPath Foundation](https://signpath.org/) пока не подтверждено. Контрольные суммы SHA-256 позволяют сравнить файлы с опубликованными, но не подтверждают личность издателя.

The project is preparing to use SignPath Foundation. The following credit applies **only to releases signed under the Foundation program**.

Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

- **Committers and reviewers** — [Nikolay Kelchin (@xbadmojox)](https://github.com/xbadmojox).
- **Approvers** — [Nikolay Kelchin (@xbadmojox)](https://github.com/xbadmojox). Release signing requests require manual approval.

### Privacy policy

Dispatcher reads process and performance data locally. Neither the application nor the installer sends telemetry, process names, network statistics or other personal data to the developer or third parties. The language preference is stored on the device. Programs launched by the user have their own network and privacy settings.

## Лицензия

Copyright © 2026 Nikolay Kelchin. Исходный код Dispatcher, включая установщик, распространяется по [GNU General Public License версии 3](LICENSE) (`GPL-3.0-only`). Сторонние библиотеки сохраняют собственные лицензии.
