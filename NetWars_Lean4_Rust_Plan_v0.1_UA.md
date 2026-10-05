# NetWars → Lean 4 + Rust
## План реконструкції механік, реалізації та перевірки — v0.1

Дата: 2026-10-05. Мова документа: українська. Ідентифікатори та проєктовані інтерфейси: англійською.

**Статус:** план, а не реалізований порт. Немає запущеної гри, проаналізованого вихідного архіву, виконаних conformance-тестів або перевірених Lean-доказів. Параметри оригіналу, які ще не досліджені, не вважаються встановленими.

## 1. Рішення щодо продукту

Мета — сучасна реалізація NetWars зі збереженням явно визначеної поведінки DOS-версії. Lean 4 задає виконувану семантику та властивості механік; Rust реалізує production-ядро, графіку, введення, звук і мережу. Результат має працювати без оригінального виконуваного файла під час звичайної гри.

NetWars оформлюється як самостійний target у стилі DOOR. Не потрібно спочатку реалізовувати весь DOOR, універсальний ігровий рушій чи загальний транслятор Lean→Rust. Сумісність структури артефактів із DOOR не означає, що його CLI або API вже існують.

За замовчуванням ціль — **DOS-механіки, сучасна Rust-оболонка**. NetWarsGL — допоміжне джерело реконструкції, а не автоматично еталон оригінальної гри. Якщо буде прийняте рішення портовати саме його поведінку, це окремий профіль, а не непомітна зміна мети.

### 1.1. Профілі

| Профіль | Призначення | Статус |
|---|---|---|
| `classic-dos` | Поведінка одного обраного DOS executable і зафіксованого середовища | Основна ціль; EXE, версія і SHA-256 ще не зафіксовані |
| `advanced-dos` | Окрема розширена DOS-версія, з власними правилами та корпусом тестів | Після classic; специфіку дослідити окремо |
| `netwarsgl-reference` | Поведінка конкретної збірки NetWarsGL для порівняння | Допоміжний профіль |
| `modern` | Явно погоджені зміни чисел, керування, мережевої поведінки чи правил | Не видається за точну DOS-сумісність |

Профіль визначає не лише параметри зброї, але й арифметику, час, порядок оновлення, політику помилок, ліміти та допустимі спостереження. У replay і snapshot записується його digest.

### 1.2. Межі першого релізу

Перший вертикальний зріз: локальний бій, простий корабель і мішень або бот, політ, постріл, влучання, завершення сценарію, headless replay. Наступний ігровий зріз додає відтворене керування, HUD/радар за дослідженим оригіналом, мінімальне меню та звук.

Не входять у перший зріз: IPX-сумісність, matchmaking, серверні акаунти, редактор кораблів, навчання нейромережі, загальна physics engine, усі історичні версії одночасно, формальний доказ GPU/драйвера/ОС.

## 2. Що підтверджено і чого ще немає

Індексований текст авторської сторінки NetWarsGL містить повідомлення про оприлюднення вихідного коду на момент припинення розробки приблизно 2005 року. Там також описано Win32/OpenGL-версію, single-player-only та binary `netwarsgl-0.4.zip`. Це повідомлення автора, а не результат аудиту архіву. [S1]

Пряме відкриття сторінки під час підготовки плану не вдалося. Source-архів не отримано. Не встановлені його точна назва, хеш, мова, структура, залежності, buildability, повнота, ліцензійні заголовки та відношення до опублікованого binary. Binary ZIP не можна автоматично вважати source ZIP.

Вихідний код оригінальної DOS NetWars у цій перевірці не підтверджено. План не покладається на його наявність.

### 2.1. Наслідки для виконання

Спочатку отримати source NetWarsGL з простежуваним походженням, прочитати умови та інвентаризувати архів. Зафіксувати build environment і перевірити, чи відповідає зібрана програма опублікованій версії. Не запускати невідомий legacy binary на основній машині.

Паралельно зафіксувати дозволений для дослідження DOS-екземпляр. Поки права на повторне використання конкретного коду або ресурсів не з’ясовані, не включати їх до публічного репозиторію чи дистрибутива. Власні тестові моделі та звуки дозволяють не блокувати технічний прототип. Це політика проєкту, не юридичний висновок щодо конкретної ліцензії.

Якщо NetWarsGL-джерела недоступні або непридатні, продовжувати через спостереження DOS-версії. Якщо DOS-референс відсутній, дозволений modern-прототип, але не статус classic-compatible.

## 3. Реконструкція предметної області

### 3.1. Мінімальна онтологія

Визначити: `Match`, `Player`, `Controller`, `Ship`, `Projectile`, `Weapon`, `Pose`, `Velocity`, `Tick`, `Resource`, `ScoreEvent`, `Observation`, `RuleProfile`.

Не ототожнювати гравця з кораблем: знищення корабля не обов’язково знищує гравця чи історію його пострілів. Не ототожнювати дію з подією: `FireRequested` — намір, `ProjectileSpawned` — наслідок виконаного правила. Контролер обирає введення, але не має права напряму змінювати authoritative state.

Сутності потребують стабільних ідентичностей. Для перевикористовуваних слотів — generation або еквівалентний захист від застарілих посилань. Власник снаряда може існувати як історична ідентичність навіть після загибелі або виходу гравця; точна політика визначається профілем.

### 3.2. Корпус джерел і правил

Для кожного правила зберігати:

```text
rule_id
profile_id + revision
statement
source_locator
confidence: observed | inferred | proposed | disputed
input_domain
observation_contract
lean_definition
rust_entry_point
fixtures
claims
known_deviations
```

`observed` означає наявність відтворюваного спостереження, а не універсальний доказ. `proposed` не може непомітно перейти у legacy-норму. Немає ручного прапорця `verified: true`: оцінка виводиться з конкретних результатів перевірки.

### 3.3. Питання, на які треба відповісти експериментом

| Область | Питання |
|---|---|
| Час | Що запускає update: таймер, ітерація циклу, elapsed time? Чи впливають FPS і CPU? |
| Керування | Які осі доступні? Яка семантика утримання кнопки, фронту натискання, автоповтору? |
| Політ | Як змінюються швидкість і орієнтація? Які межі світу та координат? |
| Числа | Розрядність, signedness, округлення, overflow, таблиці тригонометрії чи floating point? |
| Постріл | Коли дозволений? Який cooldown? Чи успадковується швидкість корабля? |
| Колізії | Точка чи траєкторія? Об’єм чи спрощений радіус? Дотик рахується? Який порядок цілей? |
| Пошкодження | Які ресурси існують, як обробляються нуль і надлишкова шкода? |
| Одночасність | Чи взаємне знищення можливе в одному update? Чи смертельне влучання скасовує постріл? |
| Боти | Які входи вони бачать? Де їхній внутрішній стан і RNG? |
| Матч | Які умови програшу, перемоги, рестарту та повторного входу? |
| Відображення | Які дані потрапляють на HUD/радар і в якій системі координат? |

Невідомі health/ammo/shield-поля не додаються як нібито встановлені механіки. Схема ресурсів уточнюється після дослідження.

## 4. Архітектура

```text
DOS executable + зафіксоване середовище ──> behavioral fixtures
NetWarsGL source/build ──────────────────> додаткові hypotheses/fixtures
                  │
                  ▼
         domain + versioned rules
                  │
                  ▼
      виконувана Lean-специфікація
                  │
          модельні теореми
                  │
                  ▼
           чисте Rust-ядро
            /      |       \
     headless    client    server
                 / | \
            render input audio
```

Окремий verification route пов’язує Rust-ядро з Lean-специфікацією через extraction і теореми відповідності. Схема вище не означає автоматичну генерацію довільного Rust з Lean.

### 4.1. Пропонований контракт ядра

Семантичний ескіз, не готовий код:

```text
step(profile, state, normalized_joint_input)
    -> Result(next_state, ordered_events)

observe(profile, state, actor)
    -> actor_observation

validate_snapshot(profile, bytes)
    -> Result(valid_state, structured_error)
```

Всі чинники, що впливають на майбутню поведінку, повинні бути у state, immutable profile або явному вході. До state входять RNG state, таймери, input latches, pending effects, AI memory, лічильники ID та поточна фаза матчу.

Сирі клавіатурні, часові та мережеві події спочатку нормалізуються. Порядок комбінації дій гравців є частиною контракту. Некоректне введення має визначену відмову і не залишає частково змінений стан.

### 4.2. Межі відповідальності

| Компонент | Відповідальність |
|---|---|
| Lean spec | Виконувані переходи, семантика арифметики, властивості та relation до Rust |
| Rust core | Authoritative gameplay без GPU, OS clock, socket I/O і прихованого RNG |
| Rust runner | Час реального процесу, квантування вводу, запуск потрібної кількості updates |
| Renderer | Читання render snapshot, камера, проєкція, HUD, візуальна інтерполяція |
| Audio | Реакція на підтверджені події; не впливає на authoritative simulation |
| Network adapter | Перевірка повідомлень, дедуплікація, формування input frames, синхронізація |
| Agent adapter | Спостереження, дії, reset/step/snapshot/replay; без обов’язкової LLM |

Камера і візуальна інтерполяція не змінюють колізії. Cosmetic RNG відокремлюється від gameplay RNG, якщо це не змінює профіль legacy. Якщо в оригіналі потоки змішані, classic має відтворювати їхній вплив, а modern — документувати відмінність.

## 5. Числа, час і порядок подій

### 5.1. Не нав’язувати оригіналу нову фізику

Для `classic-dos` спочатку встановити семантику чисел. Модель на необмежених `Int` або ідеальних `Real` не замінює семантику обмеженої машинної арифметики. Треба явно описати truncation, signed division, shifts, overflow і проміжні розрядності.

Для `modern` початковий кандидат — fixed-point для authoritative обчислень, дискретний час, визначене округлення та ширші проміжні обчислення. Формат Q і бітова ширина вибираються після оцінки діапазонів. Сам fixed-point не забезпечує детермінізм без визначеного порядку операцій і overflow.

GPU може отримувати float-представлення вже обчислених позицій. Зворотний вплив float-render state на hit detection заборонений.

### 5.2. Tick rate

Не оголошувати 60 Hz частотою оригіналу. Це лише можливий параметр modern-профілю. Classic відтворює досліджену часову модель або явно описує допустиме відхилення.

Для modern один replay має давати той самий canonical state при різній частоті рендерингу за умови однакового нормалізованого input trace. При відставанні UI можна пропустити візуальний кадр, але не непомітно викинути authoritative update.

### 5.3. Порядок усередині update

Початковий ескіз для обговорення:

```text
normalize/validate input
→ update control intent
→ movement/orientation
→ weapon activation
→ projectile motion
→ collision candidates
→ ordered resolution
→ damage/death/score
→ scheduled spawn/despawn
→ events + next state
```

Це **не встановлений порядок NetWars**. Порядок класичного профілю визначити експериментом. Не виправляти tunneling, точність колізій або одночасні смерті у classic без явної зміни профілю.

## 6. Як пов’язати Lean і Rust

Основний production-шлях — самостійне Rust-ядро. Lean reference executable використовується для тестів, відтворення і перевірки. Перший transport між ними — versioned файли або stream records, не складний FFI.

Для доказового зв’язку обрано feasibility-кандидат:

```text
pinned Rust source
→ Charon / LLBC
→ Aeneas / generated Lean
→ theorem against hand-written Lean specification
```

Офіційна документація Aeneas описує цей Rust→Lean маршрут, Lean backend і обмеження підтримуваної підмножини Rust. Тому feasibility-експеримент має передувати великому ядру. [S2]

Перший експеримент охоплює реальні для гри операції: обмежені цілі, маленький entity store, таймер зброї, lookup, зміну стану та порядок обходу. Не обмежуватися арифметичним прикладом, який нічого не говорить про майбутню структуру.

Цільовий зміст theorem:

```text
RelatedStates(rust_state, model_state)
∧ WellFormed(profile, model_state)
∧ RelatedInputs(rust_input, model_input)
⇒
  Rust extraction завершується в оголошеній області
  без логічної panic
  і повертає результат, пов’язаний з Lean step:
  next state, events або відповідну structured error.
```

Відповідність тільки успішних результатів недостатня: треба врахувати відмови й завершення. Не редагувати generated Lean, щоб приховати розбіжність. Після кожної зміни Rust extraction регенерується.

Unsupported-модулі залишаються `diff_tested` або `model_only`, а не нібито доведеними. Можна спростити representation чи використовувати Lean-код через вузький C ABI, який підтримується офіційним FFI Lean; це окрема архітектурна зміна з додатковою ABI/runtime довіреною базою. [S3]

### 6.1. Плановані властивості

| Claim | Зміст | Обмеження |
|---|---|---|
| `NW-M-001` | Valid init створює well-formed state | Лише для valid profile/config |
| `NW-M-002` | Step зберігає структурні інваріанти | Включає ID, ресурси, таймери й permitted references |
| `NW-M-003` | Replay композиційний і відтворюваний | Повний state і однаковий explicit input |
| `NW-M-004` | Постріл дозволений лише за правилом cooldown/resource | Правило спершу підтвердити для профілю |
| `NW-M-005` | Single-hit снаряд не застосовує те саме влучання двічі | Не забороняє multi-target вибух окремого типу зброї |
| `NW-M-006` | Save/load зберігає всю семантику продовження | Не тільки координати видимих об’єктів |
| `NW-M-007` | Broad phase не пропускає narrow-phase hit | Після введення такої оптимізації |
| `NW-I-001` | Extracted Rust step відповідає Lean step | По конкретних entry points, profile і toolchain |
| `NW-O-001` | Спостереження Rust відповідають DOS corpus | Емпіричне, не універсальний theorem |

Передумови перевіряються на непорожність. Для коректних legacy-багів можуть бути потрібні інші інваріанти, а не нав’язування modern-норми. Геометричні теореми стосуються конкретного дискретного алгоритму, а не «ідеальної фізики».

### 6.2. Довірена база

Окремо фіксувати Lean kernel та дозволені аксіоми, extraction toolchain, external models, rustc, build flags, serialization adapters, platform assumptions. Перевірка theorem не доводить автоматично коректність її формулювання або всіх runtime-компонентів. Офіційний Lean reference прямо розрізняє ці аспекти validation. [S6]

## 7. Референси, тести та вимірювання

### 7.1. DOS oracle

Зафіксувати executable digest, emulator version/config, CPU mode, timing, input schedule і reset procedure. Перед порівнянням запускати один сценарій двічі в самому oracle. Якщо результати різні — встановити джерело nondeterminism, а не вважати будь-яку розбіжність багом Rust.

DOSBox-X — кандидат для стенда; його debugger має засоби перегляду і дампу пам’яті. Це не готовий NetWars API: locations і семантику полів потрібно дослідити. [S4]

Початкова observation contract може містити видимі події, рахунок і час реакції. Після встановлення memory layout її можна розширити координатами та станами. Unknown або недоступне поле не отримує вигадане expected value.

### 7.2. Три незалежні порівняння

1. DOS oracle ↔ модель/порт: точність реконструкції в межах observation contract.
2. Lean model ↔ Rust core: відповідність реалізації специфікації.
3. Rust core ↔ Rust core на різних платформах: детермінізм replay у declared platform matrix.

Порівнювати canonical semantic records, не лише картинки або хеші. Hash — швидкий індикатор; при розбіжності зберігати field-level diff. Однакові Lean і Rust можуть однаково неправильно описувати DOS, тому перша вісь не зникає.

### 7.3. Початковий корпус

Idle; поворот в обидва боки; зміна швидкості; одиночний постріл; утримання fire; постріл на межі cooldown; промах; граничне влучання; закінчення lifetime; кілька кандидатів влучання; одночасні постріли; смерть власника снаряда; reuse entity slot; save/load посеред бою; порожня та гранично заповнена сцена; invalid snapshot; повторене введення.

Спочатку детерміновані fixtures, далі генерація валідних state/input і shrinking до найменшого контрприкладу. Якщо oracle не дозволяє довільні state, використовувати досяжні сценарії від reset; не ін’єктувати довільну пам’ять і не називати її штатною поведінкою гри.

### 7.4. Числові критерії як цілі, не результати

Для першого зрізу: щонайменше 20 ізольованих fixtures; replay 10 000 updates; save/load у кількох точках цього replay; нуль невиправданих відмінностей Lean↔Rust у цьому корпусі. Ці числа — запропонований acceptance gate, не оцінка достатності доказу.

Продуктивність вимірювати окремо: median/p95 update time, updates/sec, memory, allocation count і client frame time на вказаному hardware. Не обіцяти швидкість до вимірювань.

## 8. Rust-клієнт і мультиплеєр

### 8.1. Клієнт

Основний кандидат рендера — `wgpu` з окремим window/input adapter. Wgpu має native та web backend-и; доступність конкретної платформи все одно перевіряється CI і smoke tests. [S5]

Зберігати спочатку просту малополігональну подачу, а не перетворювати порт на нову гру. Окремо відновити камеру, масштаб, проєкцію і HUD. Pixel-perfect software rasterizer — самостійна майбутня задача, не прихована вимога першого порту.

Логіка не повинна залежати від ECS графічного рушія. За потреби ECS використовується лише у presentation shell, а stable ordered entity store — у core.

### 8.2. Мережа

Запланована сучасна схема: authoritative server. Клієнт передає intent, сервер визначає постріли, влучання, шкоду, score і стан. Перший network milestone — localhost/LAN, без matchmaking і публічних акаунтів.

Input message містить session/match ID, player ID, sequence, tick/target update і controls. Нормалізація визначає дублікати, late/future inputs, disconnect, відсутні команди і timeout. Порядок arrival не має бути прихованим input ядра: він або нормалізований, або явно записаний до replay.

Reliable control messages і time-sensitive snapshots мають різні delivery needs. Конкретну transport library обрати після native platform requirements, не прив’язувати core до неї.

Client prediction і reconciliation — після коректного server replay. IPX interop з оригінальним DOS binary — окремий profile/adapter із дослідженням protocol; сучасна LAN-гра не доводить IPX-сумісність.

## 9. Агентний режим

Проєктований headless API:

```text
reset(profile, scenario, seed)
observe(actor)
step(joint_input, update_count)
snapshot()
restore(snapshot)
replay(trace)
diff(trace_a, trace_b)
```

Він не вимагає LLM. Початковий бот може бути простим детермінованим контролером. Навчання політик, пакетні arenas, Python/WASM bindings — розширення після стабілізації контракту.

Розрізняти `player_observation` і `debug_full_state`; останній доступний досліднику, але не непомітно звичайному боту. Для legacy AI окремо зберегти реально досліджений доступ до інформації, навіть якщо він ширший за людський.

## 10. Структура репозиторію

Це планована структура, не перелік уже створених компонентів. На початку допустимо менше crates із чіткими модулями.

```text
netwars/
  PROJECT.md
  AGENTS.md
  Cargo.toml
  Cargo.lock
  rust-toolchain.toml
  spec/
    domain.md
    mechanics.md
    numeric-semantics.md
    observation-contracts.md
    decisions/
  references/
    manifest.yaml
    acquisition-notes.md
    rights.md
  profiles/
    classic-dos.yaml
    modern.yaml
  lean/
    lean-toolchain
    lakefile.toml
    NetWars/
      Types.lean
      Arithmetic.lean
      Step.lean
      Observe.lean
      Replay.lean
      Proofs/
    GeneratedRust/
  crates/
    netwars-core/
    netwars-headless/
    netwars-client/
    netwars-conformance/
    netwars-server/             # пізніше
  tools/
    oracle-adapter/
    extraction/
  tests/
    fixtures/
    regressions/
    traces/
  assurance/
    claims.yaml
    bindings.yaml
    tcb.yaml
    toolchains.lock.json
  evidence/
    manifests/
```

Source archives і оригінальні binaries не додаються автоматично. Manifest може посилатися на локально отриманий artifact через digest і acquisition instructions, не розповсюджуючи його.

## 11. Послідовність робіт і критерії готовності

| Етап | Робота | Критерій переходу |
|---|---|---|
| P0 — Reference pack | Отримати й інвентаризувати джерела/референси, з’ясувати права, зафіксувати profiles, запустити повторюваний DOS сценарій | Відомо, що портуємо; artifacts pinned; unknowns записані; немає удаваних підтверджень |
| P1 — Verification spike | Малий Lean step, відповідний Rust, Charon/Aeneas, shared fixture, theorem для representative subset | Extraction відтворюється; хоча б один нетривіальний implementation-bound proof; або явне рішення про інший bridge |
| P2 — Headless combat slice | Корабель/мішень, рух, постріл, влучання, завершення, snapshot/replay | Заданий trace відтворюється; core не залежить від renderer; тести й модельні claims прив’язані до source |
| P3 — Playable slice | Мінімальний клієнт, досліджене керування, камера, HUD, бот, звук | У гру можна грати; headless і rendered запуск дають однаковий semantic result на тому самому trace |
| P4 — Classic fidelity | Порівняння з DOS, числові/часові крайові випадки, доведення та оптимізація критичних функцій | Усі required observations мають evidence; невідтворене явно виключене зі scope |
| P5 — Modern network | Server, два клієнти, input policy, snapshot sync, loss/duplicate tests | Відтворюваний server replay і коректне підключення/відключення; без заяв про legacy wire compatibility |
| P6 — Extensions | Advanced profile, web build, editor, agent arenas, за потреби IPX | Кожна можливість має окрему мету, corpus і acceptance gate |

P0 і P1 можуть частково йти паралельно. Для P1 дозволена явно позначена synthetic mini-mechanic, але її theorem не є доказом правил NetWars. P3 не має чекати доведення всього продукту: рівень гарантій просто залишається локальним та явним.

### Перший пакет для implementation-agent

Почати тільки з P0 і P1. Не будувати весь renderer, matchmaking чи універсальну платформу наперед.

Очікуваний результат першого пакета: reference manifest; source/license inventory; карта модулів реально отриманого source; список невідомих mechanics; target profile draft; мінімальна формальна модель; representative Rust extraction experiment; fixture з field-level diff; журнал результатів із `pass/fail/not_run/unsupported`.

Якщо source не отримано, так і записати; не генерувати уявну карту його файлів. Якщо proof не перевірений, не додавати badge. Якщо гра не запускалася, не писати «сумісність підтверджено».

## 12. Релізні гарантії та ризики

Кожний реліз окремо повідомляє:

- яку поведінку і якого executable/profile відтворено;
- які Lean-властивості перевірені;
- які Rust entry points пов’язані з proofs;
- який corpus пройдено і які області не тестувалися;
- які artifact/toolchain hashes відповідають evidence;
- що залишається у довіреній базі або поза гарантіями.

Наявність правильного Lean step не підтверджує його відповідність DOS. Успішне differential testing не замінює implementation-refinement theorem. Hash не замінює семантичний comparator. Публікація source не встановлює автоматично права на всі вкладені ресурси. Недоступний oracle не дорівнює pass.

Головні ризики: неповні джерела; різниця NetWarsGL і DOS; залежність від часу; невстановлена арифметика; складні геометричні edge cases; недоступна extraction-підмножина; надмірна інфраструктура до першої гри. Для кожного ризику є ранній gate, а не оптимістичне припущення.

**Перший практичний результат: одна відтворювана сутичка, що проходить через конкретне правило, Lean-модель, Rust-реалізацію й перевірку відповідності.**

## Джерела та обмеження перевірки

[S1] Авторська сторінка NetWarsGL; використано індексовані фрагменти про source release, binary і single-player-only. Source archive не досліджено.

`https://www.mininova.de/netwars/netwars.html`

[S2] Aeneas, офіційний README: Charon/LLBC, Lean backend, обмеження та external models. Версії для цього проєкту ще не обрано; `main/latest` не є pin.

`https://github.com/AeneasVerif/aeneas`

[S3] Lean Language Reference: Foreign Function Interface.

`https://lean-lang.org/doc/reference/latest/Run-Time-Code/Foreign-Function-Interface/`

[S4] DOSBox-X, офіційний README.debugger: команди debug і memory dump. NetWars-specific instrumentation ще немає.

`https://github.com/joncampbell123/dosbox-x/blob/master/README.debugger`

[S5] Wgpu, офіційна сторінка: native/web graphics backend-и.

`https://wgpu.rs/`

[S6] Lean Language Reference: Validating a Lean Proof.

`https://lean-lang.org/doc/reference/latest/ValidatingProofs/`

Контекст користувацької методології: `DOOR-SPEC-v0.1.md` і `universal_formal_game_kernel_SPEC.md`, переглянуті через Library. Використані принципи явних профілів, observation contracts, розділення actions/events/observations та відокремлення model proofs від implementation evidence. Цей план не вимагає реалізації універсального game kernel і не переносить його просторові абстракції до NetWars без окремої перевірки придатності.
