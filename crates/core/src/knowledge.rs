//! Built-in bilingual (English + Arabic) offline knowledge base for Smooth Companion.
//! Zero dependencies, zero network access, and 0% idle CPU.
use crate::agent::AgentPage;

pub struct KbEntry {
    /// Searchable keywords & sample phrasings in English and Arabic.
    pub keywords: &'static str,
    pub en: &'static str,
    pub ar: &'static str,
    pub page: Option<AgentPage>,
}

pub const KB: &[KbEntry] = &[
    // --- Smooth features & troubleshooting ---
    KbEntry {
        keywords: "smooth shell taskbar windows 11 about سموث تعريف البرنامج شريط المهام",
        en: "Smooth is a fast, native Windows 11 taskbar and shell written in Rust. It replaces the default taskbar with modular glass islands, quick settings, clipboard history, virtual desktops, and a living Companion — at 0% idle CPU.",
        ar: "Smooth هو شريط مهام وواجهة خفيفة لـ Windows 11 مكتوبة بلغة Rust. يستبدل الشريط الافتراضي بجزر زجاجية، إعدادات سريعة، حافظة، أسطح مكتب متعددة، وروبوت Companion تفاعلي مع استهلاك 0% للمعالج عند الخمول.",
        page: Some(AgentPage::SettingsGeneral),
    },
    KbEntry {
        keywords: "move taskbar top bottom auto hide position bar edge انقل الشريط اعلى اسفل اخفاء تلقائي موضع",
        en: "You can move the taskbar to the Top or Bottom, enable Auto-hide, or drag islands along the bar to reorder them. Just tell me \"move bar to top\" or \"auto hide bar\", or open Bar settings.",
        ar: "يمكنك نقل الشريط للأعلى أو الأسفل، تفعيل الإخفاء التلقائي، أو سحب الجزر لإعادة ترتيبها. يمكنك فقط قول \"انقل الشريط للأعلى\" أو \"أخفِ الشريط تلقائياً\" أو فتح إعدادات الشريط.",
        page: Some(AgentPage::SettingsBar),
    },
    KbEntry {
        keywords: "customize quick settings tiles buttons screenshot copy text record تخصيص الازرار الاعدادات السريعة البلاطات",
        en: "Both the 4 top tiles and the 8 shortcut buttons in Quick Settings are customizable. Right-click any tile/button in Quick Settings to swap it, or configure all slots in Settings → Bar.",
        ar: "يمكنك تخصيص البلاطات الأربع العلوية والأزرار الثمانية في الإعدادات السريعة. انقر بالزر الأيمن على أي زر داخل Quick Settings لتبديله فوراً، أو عدّلها كلها من Settings → Bar.",
        page: Some(AgentPage::SettingsBar),
    },
    KbEntry {
        keywords: "brightness multiple monitors second screen slider scroll wheel السطوع الاضاءة شاشتين شاشة ثانية عجلة الماوس",
        en: "The main brightness slider controls all connected monitors together. Click the arrow beside it to adjust each monitor individually, and use your scroll wheel directly over the volume or brightness sliders.",
        ar: "شريط الإضاءة الرئيسي يتحكم بسطوع جميع الشاشات المتصلة معاً. اضغط على السهم بجانبه لتعديل كل شاشة على حدة، ويمكنك استخدام عجلة الماوس (Scroll Wheel) مباشرة فوق شريطي الصوت والإضاءة.",
        page: Some(AgentPage::Quick),
    },
    KbEntry {
        keywords: "smooth shortcuts hotkeys win+c win+a win+n win+v alt+tab اختصارات سموث مفاتيح الاختصار",
        en: "Smooth shortcuts: Win (Start & Search), Win+1..9 (Bar apps), Win+A (Quick settings), Win+N (Home & Notifications), Win+V (Clipboard), Win+C (Companion chat), and Alt+Tab (Live window switcher).",
        ar: "أهم اختصارات Smooth: Win (قائمة ابدأ والبحث)، Win+1..9 (تطبيقات الشريط)، Win+A (الإعدادات السريعة)، Win+N (الإشعارات)، Win+V (الحافظة)، Win+C (محادثة Companion)، و Alt+Tab (مبدّل النوافذ).",
        page: Some(AgentPage::SettingsKeys),
    },
    KbEntry {
        keywords: "restore windows taskbar taskkill crash disappeared missing استعادة شريط ويندوز اختفى الشريط اغلاق قسري",
        en: "Smooth runs a tiny watchdog guard that automatically restores the Windows taskbar even after a crash or taskkill /F. You can also run `smooth.exe --restore` at any time to bring it back.",
        ar: "يعمل مع Smooth حارس خفيف يعيد شريط Windows تلقائياً حتى بعد الإغلاق القسري بـ taskkill /F. ويمكنك أيضاً تشغيل `smooth.exe --restore` في أي وقت لاستعادة شريط Windows فوراً.",
        page: None,
    },
    KbEntry {
        keywords: "virtual desktops multitasking switch new desktop close اسطح المكتب تعدد المهام سطح مكتب جديد",
        en: "Hover or click the Desktops button on the bar to preview, switch, create, or close virtual desktops. You can also drag files over a desktop to switch to it, or tell me \"new desktop\".",
        ar: "مرّر الماوس أو انقر على زر أسطح المكتب في الشريط لمعاينة الأسطح والتبديل بينها أو إنشاء سطح جديد أو إغلاقه، ويمكنك أيضاً أن تطلب مني \"سطح مكتب جديد\".",
        page: Some(AgentPage::Desktops),
    },
    KbEntry {
        keywords: "drag drop files spring loading open app سحب وافلات الملفات نقل ملف لتطبيق",
        en: "Drag any file or text over an app icon, window preview, or virtual desktop on the bar and hold briefly — Smooth automatically brings that window or desktop forward so you can drop straight into it.",
        ar: "اسحب أي ملف أو نص فوق أيقونة تطبيق أو معاينة نافذة أو سطح مكتب في الشريط وانتظر لحظة قصيرة، وسيفتح Smooth تلك النافذة تلقائياً لإفلات الملف داخلها.",
        page: None,
    },
    KbEntry {
        keywords: "games fullscreen step aside win key game mode الالعاب وضع الالعاب ملء الشاشة",
        en: "When Step aside for games is enabled in Settings → General, Smooth hides automatically during full-screen games. Pressing Win minimizes the game cleanly and keeps Start focused.",
        ar: "عند تفعيل Step aside for games في الإعدادات العامة، يختفي الشريط تلقائياً أثناء الألعاب بملء الشاشة، وعند ضغط زر Windows يتم تصغير اللعبة وإبقاء قائمة ابدأ ظاهرة.",
        page: Some(AgentPage::SettingsGeneral),
    },
    KbEntry {
        keywords: "ollama gemini openai local llm api key free setup lm studio groq openrouter اعداد الذكاء الاصطناعي اولاما جيميني مفتاح مجاني",
        en: "In Settings → AI limits, choose Built-in (100% offline, 0% CPU), Ollama (local models or any /v1 server like LM Studio), Gemini (free Google AI Studio key), or OpenAI-compatible endpoints (like Groq or OpenRouter).",
        ar: "من Settings → AI limits يمكنك اختيار Built-in (بدون إنترنت وبـ 0% معالج)، أو Ollama (للنماذج المحلية أو أي خادم /v1 مثل LM Studio)، أو Gemini (مفتاح مجاني من Google AI Studio)، أو OpenAI-compatible (مثل Groq أو OpenRouter).",
        page: Some(AgentPage::SettingsAi),
    },
    KbEntry {
        keywords: "ai limits claude codex t3 code usage quota حدود الذكاء الاصطناعي استخدام كلود كودكس",
        en: "AI limits tracks your remaining rate-limit quota for Claude Code, Codex, T3 Code, or custom JSON endpoints directly on the bar so you know when your usage window resets.",
        ar: "ميزة AI limits تراقب حصتك المتبقية من استخدام Claude Code و Codex و T3 Code أو ملفات JSON مخصصة وتعرضها على الشريط لتعرف متى يتجدد الحد.",
        page: Some(AgentPage::SettingsAi),
    },
    KbEntry {
        keywords: "companion robot eyes poke angry drag dizzy weather music stickers الروبوت العيون غضب دوار الطقس الموسيقى الملصقات",
        en: "Your Companion lives on the primary taskbar: click to open chat, press-and-hold to drag (shake fast to make it dizzy!), poke repeatedly to annoy it, and it reacts to music, weather, and notifications.",
        ar: "الروبوت Companion يعيش في الشريط الرئيسي: انقر لفتح المحادثة، اضغط مطولاً لتحريكه (هزّه بسرعة ليصاب بالدوار!)، انقر مراراً ليغضب، كما يتفاعل تلقائياً مع الموسيقى والطقس والإشعارات.",
        page: Some(AgentPage::SettingsBar),
    },
    KbEntry {
        keywords: "emoji pen menu touch keyboard system tray icons الايموجي قائمة القلم لوحة المفاتيح اللمسية ايقونات الشريط",
        en: "Enable Emoji and more, Pen menu, and Touch keyboard as direct bar icons in Settings → Bar → System tray icons, or add them to your 8 Quick Actions buttons.",
        ar: "يمكنك تفعيل أيقونات الإيموجي وقائمة القلم ولوحة المفاتيح اللمسية مباشرة على الشريط من Settings → Bar → System tray icons، أو إضافتها ضمن أزرار Quick Actions الثمانية.",
        page: Some(AgentPage::SettingsBar),
    },
    KbEntry {
        keywords: "startup boot start with windows autostart الاقلاع التلقائي التشغيل مع ويندوز",
        en: "Turn on Start with Windows in Settings → General. For the most reliable startup (avoiding OneDrive delays), install Smooth locally with `smooth.exe --install` and avoid 'Run as administrator'.",
        ar: "فعّل Start with Windows من الإعدادات العامة. لأفضل موثوقية عند الإقلاع (بعيداً عن OneDrive)، ثبّت البرنامج محلياً بالأمر `smooth.exe --install` وتجنب تفعيل التشغيل كمسؤول.",
        page: Some(AgentPage::SettingsGeneral),
    },
    KbEntry {
        keywords: "language keyboard input switcher arabic english لغة الكتابة تبديل اللغة",
        en: "Click the language code (EN / AR) on the taskbar to switch to the next keyboard layout immediately, or click it inside Quick Settings to pick from all installed layouts.",
        ar: "انقر على رمز اللغة (EN / AR) في الشريط للتبديل الفوري للغة التالية، أو انقر عليه داخل الإعدادات السريعة لاختيار أي لغة من قائمة اللغات المثبتة.",
        page: Some(AgentPage::Quick),
    },
    KbEntry {
        keywords: "wifi adapter switch wireless network واي فاي محول الشبكة",
        en: "If your PC has multiple Wi-Fi adapters, open Quick Settings → Wi-Fi and use the adapter dropdown at the top to switch between them.",
        ar: "إذا كان لديك أكثر من محوّل Wi-Fi، افتح الإعدادات السريعة ثم Wi-Fi واستخدم القائمة المنسدلة في الأعلى للتبديل بين المحوّلات.",
        page: Some(AgentPage::Quick),
    },
    KbEntry {
        keywords: "what can you do help commands list agent ماذا تستطيع ان تفعل اوامر المساعدة",
        en: "Offline, I can answer Smooth & tech questions, do math & unit conversions, tell live PC stats/time/weather, AND run commands like:\n• \"Move bar to top\" / \"Dark mode\"\n• \"Brightness 50%\" / \"Volume 70%\"\n• \"Focus 25\" / \"Todo: review code\"\n• \"Flip a coin\" / \"Tell a joke\"",
        ar: "بدون إنترنت أستطيع الإجابة عن Smooth والتقنية، الحساب وتحويل الوحدات، إخبارك بالوقت والطقس وحالة جهازك، وتنفيذ أوامر مثل:\n• \"انقل الشريط للأعلى\" / \"الوضع الليلي\"\n• \"الإضاءة 50%\" / \"الصوت 70%\"\n• \"تركيز 25 دقيقة\" / \"أضف مهمة: مراجعة الكود\"\n• \"ارمي عملة\" / \"قول نكتة\"",
        page: None,
    },

    // --- Windows 11 mastery & troubleshooting ---
    KbEntry {
        keywords: "screenshot snipping tool capture screen تصوير الشاشة لقطة شاشة سكرين شوت",
        en: "Press Win+Shift+S (or click Screenshot in Quick Settings) to capture any region, window, or full screen. Press Win+Shift+R to record video directly with Snipping Tool.",
        ar: "اضغط Win+Shift+S (أو زر Screenshot في الإعدادات السريعة) لتصوير جزء أو نافذة أو كامل الشاشة، واضغط Win+Shift+R لتسجيل الشاشة فيديو مباشرة.",
        page: Some(AgentPage::Quick),
    },
    KbEntry {
        keywords: "windows shortcuts ctrl+c ctrl+v ctrl+z win+e win+l win+d alt+f4 اختصارات ويندوز نسخ لصق تراجع",
        en: "Handy Windows shortcuts: Ctrl+C/V/X (copy/paste/cut), Ctrl+Z/Y (undo/redo), Ctrl+Shift+T (reopen closed tab), Win+E (Explorer), Win+L (Lock), Win+D (Desktop), Win+Arrows (snap windows), Ctrl+Shift+Esc (Task Manager).",
        ar: "أهم اختصارات Windows: Ctrl+C/V/X (نسخ/لصق/قص)، Ctrl+Z/Y (تراجع/إعادة)، Ctrl+Shift+T (استعادة تبويب مغلق)، Win+E (الملفات)، Win+L (قفل الشاشة)، Win+Arrows (تقسيم النوافذ)، Ctrl+Shift+Esc (مدير المهام).",
        page: None,
    },
    KbEntry {
        keywords: "slow pc lag speed up optimize ram disk performance بطء الجهاز تسريع الحاسوب لاق",
        en: "To speed up a slow Windows PC: check Task Manager (Ctrl+Shift+Esc) for heavy background apps, disable unnecessary Startup apps, keep at least 15% SSD space free, and update GPU drivers.",
        ar: "لتسريع جهاز بطيء: افحص مدير المهام (Ctrl+Shift+Esc) لإغلاق البرامج الثقيلة في الخلفية، عطّل برامج الإقلاع غير الضرورية، اترك 15% مساحة فارغة على القرص SSD، وحدّث تعريفات كرت الشاشة.",
        page: None,
    },
    KbEntry {
        keywords: "internet not working wifi fix dns ipconfig flushdns troubleshoot مشكلة الانترنت اصلاح الشبكة",
        en: "Quick network fixes on Windows: toggle Wi-Fi off/on, restart your router, or run `ipconfig /flushdns` in Terminal. If sites fail to load while ping works, try setting DNS to 1.1.1.1 or 8.8.8.8.",
        ar: "لإصلاح مشاكل الإنترنت: أعد تشغيل الواي فاي أو الراوتر، أو نفّذ الأمر `ipconfig /flushdns` في الطرفية. وإذا كانت المواقع لا تفتح رغم الاتصال جرّب تغيير DNS إلى 1.1.1.1 أو 8.8.8.8.",
        page: Some(AgentPage::Quick),
    },
    KbEntry {
        keywords: "freeze hung app force close unresponsive task manager برنامج معلق اغلاق اجباري",
        en: "If an app freezes, press Alt+F4 first. If it still won't close, open Task Manager (Ctrl+Shift+Esc), select the app, and click End task. If the screen freezes, Win+Ctrl+Shift+B restarts the graphics driver safely.",
        ar: "إذا تجمد برنامج اضغط Alt+F4، وإن لم يستجب افتح مدير المهام (Ctrl+Shift+Esc) واختر End task. وإذا تجمدت الشاشة نفسها فاضغط Win+Ctrl+Shift+B لإعادة تشغيل تعريف الشاشة بأمان.",
        page: None,
    },
    KbEntry {
        keywords: "bsod blue screen crash error شاشة زرقاء خطأ النظام",
        en: "A Blue Screen (BSOD) usually points to a driver issue, RAM instability, overheating, or corrupted system files. Note the stop code, update drivers, and run `sfc /scannow` as administrator to repair Windows files.",
        ar: "الشاشة الزرقاء (BSOD) سببها غالباً تعريف غير مستقر أو الرام أو حرارة مرتفعة أو تلف ملفات النظام. دوّن رمز الخطأ، حدّث التعريفات، ونفّذ `sfc /scannow` كمسؤول لإصلاح ملفات Windows.",
        page: None,
    },
    KbEntry {
        keywords: "disk space full storage cleanup temp files مساحة القرص ممتلئ تنظيف الملفات",
        en: "To free disk space on Windows 11, open Settings → System → Storage → Cleanup recommendations (Storage Sense) to safely clear temporary files, Recycle Bin, and old Windows Update caches.",
        ar: "لتفريغ مساحة القرص في Windows 11 افتح Settings → System → Storage → Cleanup recommendations لحذف الملفات المؤقتة ومخلفات التحديثات القديمة بأمان.",
        page: None,
    },

    // --- Programming, Computer Science & AI ---
    KbEntry {
        keywords: "rust programming language ownership borrow checker cargo memory safety لغة راست برمجة",
        en: "Rust is a systems programming language focused on speed and memory safety without a garbage collector. Its ownership and borrow checker prevent null-pointer bugs and data races at compile time — Smooth itself is written in Rust!",
        ar: "Rust هي لغة برمجة أنظمة فائقة السرعة تضمن أمان الذاكرة بدون جامع قمامة (Garbage Collector). نظام الملكية (Ownership) يمنع أخطاء الذاكرة وتسابق البيانات وقت الترجمة — و Smooth نفسه مبني بلغة Rust!",
        page: None,
    },
    KbEntry {
        keywords: "python programming language pip venv script لغة بايثون برمجة",
        en: "Python is a high-level, readable programming language widely used for automation, web backends, data science, and AI. Use `python -m venv .venv` to keep project packages cleanly isolated.",
        ar: "Python لغة برمجة عالية المستوى وسهلة القراءة، شائعة جداً في الأتمتة، الويب، تحليل البيانات، والذكاء الاصطناعي. يُنصح باستخدام `python -m venv .venv` لعزل مكتبات كل مشروع.",
        page: None,
    },
    KbEntry {
        keywords: "javascript typescript js ts web frontend nodejs جافاسكربت تايبسكربت الويب",
        en: "JavaScript powers interactive web pages and servers (via Node.js/Bun/Deno). TypeScript adds static type checking on top of JavaScript, catching bugs early while compiling down to plain JS.",
        ar: "JavaScript هي لغة الويب التفاعلية وتعمل أيضاً على الخادم عبر Node.js، بينما تضيف TypeScript فحص الأنواع الثابت فوقها لاكتشاف الأخطاء مبكراً قبل التشغيل.",
        page: None,
    },
    KbEntry {
        keywords: "html css web design layout flexbox grid تصميم مواقع صفحات الويب",
        en: "HTML defines the structure and content of a webpage (headings, links, forms), while CSS controls its layout, colours, typography, and responsive design (Flexbox and Grid).",
        ar: "HTML تحدد هيكل ومحتوى صفحة الويب (عناوين، روابط، نماذج)، بينما تتحكم CSS بالتنسيق والألوان والخطوط والتصميم المتجاوب باستخدام Flexbox و Grid.",
        page: None,
    },
    KbEntry {
        keywords: "c c++ cpp systems pointers memory لغة سي بلس بلس",
        en: "C and C++ are compiled systems languages offering direct hardware and memory control, widely used in operating systems, game engines, and embedded devices.",
        ar: "C و C++ لغتا برمجة قريبتان من العتاد وتوفران تحكماً مباشراً بالذاكرة وأداءً عالياً، وتُستخدمان في أنظمة التشغيل ومحركات الألعاب والأنظمة المدمجة.",
        page: None,
    },
    KbEntry {
        keywords: "sql database postgres sqlite mysql query table قواعد البيانات استعلام",
        en: "SQL (Structured Query Language) manages relational databases like PostgreSQL, SQLite, and MySQL using queries such as SELECT, INSERT, UPDATE, DELETE, and JOIN.",
        ar: "SQL هي لغة إدارة قواعد البيانات العلائقية مثل PostgreSQL و SQLite و MySQL عبر أوامر مثل SELECT و INSERT و UPDATE و DELETE و JOIN.",
        page: None,
    },
    KbEntry {
        keywords: "variable function loop array list dictionary map coding basics متغير دالة حلقة مصفوفة برمجة",
        en: "Core programming building blocks: Variables store values, Functions group reusable logic, Loops (`for`/`while`) repeat work, Arrays/Lists store ordered items, and Maps/Dictionaries link keys to values for O(1) lookup.",
        ar: "أساسيات البرمجة: المتغيرات (Variables) لتخزين القيم، الدوال (Functions) لتنظيم الكود وإعادة استخدامه، الحلقات (Loops) للتكرار، المصفوفات (Arrays) للقوائم المرتبة، والقواميس (Maps/Dictionaries) للبحث السريع بالمفتاح.",
        page: None,
    },
    KbEntry {
        keywords: "oop object oriented programming class inheritance polymorphism encapsulation البرمجة كائنية التوجه",
        en: "Object-Oriented Programming (OOP) organizes code around objects combining data and behavior, built on four pillars: Encapsulation, Abstraction, Inheritance, and Polymorphism.",
        ar: "البرمجة كائنية التوجه (OOP) تنظّم الكود في كائنات تجمع البيانات والسلوك، وتقوم على 4 ركائز: التغليف (Encapsulation)، التجريد (Abstraction)، الوراثة (Inheritance)، وتعدد الأشكال (Polymorphism).",
        page: None,
    },
    KbEntry {
        keywords: "big o time complexity algorithm sorting binary search تعقيد الخوارزميات البحث الثنائي",
        en: "Big-O describes how runtime or memory grows with input size n: O(1) constant (hash lookup), O(log n) logarithmic (binary search), O(n) linear scan, O(n log n) efficient sort, and O(n²) nested loops.",
        ar: "تدوين Big-O يقيس نمو الزمن أو الذاكرة مع حجم البيانات n: مثل O(1) ثابت، O(log n) لوغاريتمي (البحث الثنائي)، O(n) خطي، O(n log n) للفرز السريع، و O(n²) للحلقات المتداخلة.",
        page: None,
    },
    KbEntry {
        keywords: "git github commit branch pull request merge push clone جيت جيت هب",
        en: "Git tracks code history locally (`git status`, `git add`, `git commit`, `git branch`). GitHub hosts Git repositories online for collaboration, forks, issues, and Pull Requests.",
        ar: "Git نظام لتتبع نسخ الكود محلياً (`git status` و `git commit` و `git branch`)، بينما GitHub منصة سحابية لاستضافة مستودعات Git والتعاون عبر الـ Fork و Pull Requests.",
        page: None,
    },
    KbEntry {
        keywords: "api rest http status 200 404 500 json endpoint واجهة برمجية",
        en: "An API lets programs talk to each other. REST APIs exchange JSON over HTTP: 200 OK (success), 400 Bad Request, 401/403 Unauthorized, 404 Not Found, 429 Too Many Requests, and 500 Server Error.",
        ar: "الـ API هي واجهة تسمح للبرامج بالتواصل. في REST/HTTP تُرسل البيانات غالباً بصيغة JSON: الرمز 200 يعني نجاح، 401/403 مشكلة صلاحية، 404 غير موجود، 429 تجاوز الحد، و 500 خطأ من الخادم.",
        page: None,
    },
    KbEntry {
        keywords: "ai artificial intelligence machine learning deep learning llm neural network الذكاء الاصطناعي تعلم الالة التعلم العميق",
        en: "AI is the broad field of smart systems; Machine Learning learns patterns from data; Deep Learning uses multi-layer neural networks; and LLMs (Large Language Models) predict text tokens to reason, write, and code.",
        ar: "الذكاء الاصطناعي (AI) هو المجال الأشمل؛ تعلّم الآلة (ML) يستخرج الأنماط من البيانات؛ التعلّم العميق يستخدم الشبكات العصبية متعددة الطبقات؛ والنماذج اللغوية الكبيرة (LLMs) تولّد النصوص والأكواد وتفهم السياق.",
        page: None,
    },
    KbEntry {
        keywords: "tfidf cosine similarity rag embeddings retrieval chatbot تشابه النصوص شات بوت",
        en: "TF-IDF weighs rare informative words higher than common words, and Cosine Similarity measures how close two text vectors point — that's the exact fast, 0%-idle-CPU technique powering my built-in search!",
        ar: "خوارزمية TF-IDF تعطي وزناً أعلى للكلمات المميزة مقارنة بالكلمات الشائعة، ويقيس تشابه جيب التمام (Cosine Similarity) مدى تقارب سؤال المستخدم مع قاعدة المعرفة — وهي نفس التقنية السريعة التي أعمل بها الآن بدون إنترنت!",
        page: None,
    },
    KbEntry {
        keywords: "docker container virtual machine vm دوكر حاويات",
        en: "Docker packages an app and all its dependencies into a lightweight container that runs identically on any machine, sharing the host OS kernel (much lighter than a full Virtual Machine).",
        ar: "Docker يحزم التطبيق مع كل مكتباته داخل حاوية خفيفة تعمل بنفس الشكل على أي جهاز، وتشارك نواة النظام المضيف لذا فهي أخف وأسرع بكثير من الأجهزة الافتراضية الكاملة (VM).",
        page: None,
    },
    KbEntry {
        keywords: "cybersecurity password 2fa phishing virus security malware الامن السيبراني كلمة مرور حماية",
        en: "Core security habits: use a password manager with unique passwords, enable 2FA (authenticator app over SMS), keep OS/browsers updated, and never run unknown attachments or verify links before signing in.",
        ar: "أهم قواعد الأمان الرقمي: استخدم مدير كلمات مرور بكلمات فريدة، فعّل المصادقة الثنائية (2FA)، حدّث النظام والمتصفح باستمرار، وتحقّق من الروابط قبل تسجيل الدخول أو تشغيل ملفات غير موثوقة.",
        page: None,
    },
    KbEntry {
        keywords: "https ssl tls dns ip address vpn internet network الانترنت التشفير الشبكات",
        en: "IP addresses identify devices on a network, DNS translates domain names (like github.com) into IPs, and HTTPS encrypts your traffic with TLS so nobody on the network can read or tamper with it.",
        ar: "عنوان IP يحدّد الجهاز على الشبكة، و DNS يترجم اسم الموقع إلى عنوان IP، أما HTTPS فيشفّر اتصالك عبر TLS لمنع التجسس أو التعديل على البيانات أثناء انتقالها.",
        page: None,
    },
    KbEntry {
        keywords: "gpu cpu ram ssd hardware computer parts الفرق بين المعالج وكرت الشاشة الرام",
        en: "CPU is the general brain handling OS & app logic; GPU runs thousands of parallel math operations (games, 3D, AI); RAM is fast temporary memory for open apps; SSD is permanent fast storage.",
        ar: "المعالج (CPU) هو العقل العام لإدارة النظام والبرامج؛ كرت الشاشة (GPU) يعالج آلاف العمليات المتوازية (الألعاب والرسوم والذكاء الاصطناعي)؛ الرام (RAM) ذاكرة مؤقتة سريعة للبرامج المفتوحة؛ والـ SSD للتخزين الدائم السريع.",
        page: None,
    },
    KbEntry {
        keywords: "markdown syntax formatting bold code link ماركداون تنسيق النصوص",
        en: "Quick Markdown syntax: `# Heading`, `**bold**`, `*italic*`, `` `inline code` ``, `[link](https://example.com)`, and triple backticks for code blocks.",
        ar: "تنسيق Markdown السريع: `# عنوان`، `**عريض**`، `*مائل*`، `` `كود` ``، `[رابط](https://example.com)`، وثلاث علامات backtick لكتل الكود.",
        page: None,
    },

    // --- Productivity, health & everyday tips ---
    KbEntry {
        keywords: "pomodoro focus productivity study work tips بومودورو التركيز الدراسة الانتاجية",
        en: "The Pomodoro technique splits work into 25-minute deep focus sprints followed by a 5-minute break. Want to try one now? Just tell me \"focus 25\"!",
        ar: "تقنية بومودورو (Pomodoro) تقسّم العمل إلى جلسات تركيز عميق مدتها 25 دقيقة تليها استراحة 5 دقائق. هل نبدأ واحدة الآن؟ فقط اكتب \"تركيز 25 دقيقة\"!",
        page: Some(AgentPage::Home),
    },
    KbEntry {
        keywords: "eye strain 20-20-20 blue light sleep tired eyes اجهاد العين راحة العين النوم",
        en: "Protect your eyes with the 20-20-20 rule: every 20 minutes, look at something 20 feet (6m) away for 20 seconds. At night, tell me \"night light\" to warm your screen colours.",
        ar: "لحماية عينيك طبّق قاعدة 20-20-20: كل 20 دقيقة انظر لشيء بعيد (6 أمتار) لمدة 20 ثانية. وفي المساء يمكنك أن تطلب مني \"الضوء الليلي\" لتدفئة ألوان الشاشة.",
        page: None,
    },
    KbEntry {
        keywords: "study tips learn coding fast how to learn نصائح الدراسة تعلم البرمجة",
        en: "Best way to learn coding fast: pick one language (like Python or Rust), build tiny real projects every week instead of only watching tutorials, read error messages carefully, and practice daily in short focused sessions.",
        ar: "أفضل طريقة لتعلّم البرمجة بسرعة: اختر لغة واحدة (مثل Python أو Rust)، ابنِ مشاريع صغيرة حقيقية كل أسبوع بدل الاكتفاء بالمشاهدة، اقرأ رسائل الأخطاء بعناية، وتدرّب يومياً بجلسات قصيرة مركّزة.",
        page: None,
    },
    KbEntry {
        keywords: "sleep hours insomnia better rest health النوم ساعات النوم الارق راحة",
        en: "Most adults function best with 7–9 hours of sleep. Keep a consistent wake time, dim screens or turn on Night light 1 hour before bed, and avoid caffeine late in the afternoon.",
        ar: "يحتاج أغلب البالغين بين 7 و9 ساعات نوم يومياً. حافظ على وقت استيقاظ ثابت، فعّل الضوء الليلي (Night light) قبل النوم بساعة، وتجنب الكافيين في المساء.",
        page: None,
    },
    KbEntry {
        keywords: "water hydration drink health desk posture stretch شرب الماء الجلوس الظهر تمارين",
        en: "Healthy desk habits: keep water nearby (sip regularly), stand or stretch every 45–60 minutes, keep your screen at eye level, and relax your shoulders while typing.",
        ar: "عادات صحية أمام الحاسوب: أبقِ كوب ماء قريباً منك، تحرّك وتمدّد كل 45–60 دقيقة، اجعل أعلى الشاشة بمستوى عينيك، وأرخِ كتفيك أثناء الكتابة.",
        page: None,
    },
    KbEntry {
        keywords: "procrastination motivation habits start working التسويف الكسل بدء العمل التحفيز",
        en: "To beat procrastination, use the 2-minute rule: commit to working on just the first tiny step for 2 minutes (or start a 10-minute focus timer). Starting is the hardest part — momentum usually follows.",
        ar: "للتغلب على التسويف طبّق قاعدة الدقيقتين: ابدأ بأصغر خطوة ممكنة لمدة دقيقتين فقط (أو شغّل مؤقت تركيز 10 دقائق). أصعب جزء هو البداية، وبعدها يأتي الاستمرار تلقائياً.",
        page: Some(AgentPage::Home),
    },
    KbEntry {
        keywords: "email writing professional message resume cv كتابة ايميل رسالة رسمية سيرة ذاتية",
        en: "Clear professional emails have 4 parts: a specific subject line, a brief greeting, the key ask or update in the first 2 lines, and a clear next step or sign-off.",
        ar: "الإيميل الاحترافي الواضح يتكون من 4 أجزاء: عنوان محدد، تحية مختصرة، الهدف الرئيسي في أول سطرين، وخاتمة واضحة بالخطوة المطلوبة.",
        page: None,
    },

    // --- Terminal, Linux, File Formats & Hardware ---
    KbEntry {
        keywords: "terminal command line powershell cmd linux bash commands الطرفية اوامر الكوماند لينكس",
        en: "Useful terminal commands: `cd` (change folder), `ls`/`dir` (list files), `mkdir` (new folder), `ping` (test connection), `ipconfig` (network info), and `Ctrl+C` (stop a running command).",
        ar: "أوامر مفيدة في الطرفية: `cd` (تغيير المجلد)، `ls`/`dir` (عرض الملفات)، `mkdir` (إنشاء مجلد)، `ping` (فحص الاتصال)، `ipconfig` (معلومات الشبكة)، و `Ctrl+C` (إيقاف الأمر الحالي).",
        page: None,
    },
    KbEntry {
        keywords: "linux ubuntu distro open source operating system لينكس اوبونتو نظام تشغيل",
        en: "Linux is a free, open-source OS kernel powering most cloud servers, Android phones, and developer desktops (like Ubuntu, Fedora, and Arch). On Windows 11, you can run Linux natively via WSL (`wsl --install`).",
        ar: "Linux نواة نظام تشغيل حرة ومفتوحة المصدر تُشغّل معظم الخوادم السحابية وهواتف Android وتوزيعات مثل Ubuntu و Fedora. وعلى Windows 11 يمكنك تشغيله مباشرة عبر WSL بالأمر `wsl --install`.",
        page: None,
    },
    KbEntry {
        keywords: "png jpg jpeg webp svg image format difference صيغ الصور الفرق بين",
        en: "Image formats at a glance: JPG is small and best for photos; PNG is lossless and supports transparency (great for UI/screenshots); WebP gives tiny file sizes for web; SVG is vector graphics that stay sharp at any zoom.",
        ar: "الفرق بين صيغ الصور: JPG خفيفة ومناسبة للصور الفوتوغرافية؛ PNG بدون فقدان جودة وتدعم الشفافية؛ WebP بحجم صغير جداً للويب؛ و SVG رسوم متجهة تبقى حادة مهما كبّرتها.",
        page: None,
    },
    KbEntry {
        keywords: "zip rar 7z pdf file compress archive ضغط الملفات ملف مضغوط",
        en: "ZIP, 7z, and RAR bundle and compress files into a single archive (Windows 11 can extract all three natively!). PDF preserves exact document layout across every device and printer.",
        ar: "صيغ ZIP و 7z و RAR تجمع وتضغط الملفات في أرشيف واحد (و Windows 11 يفك ضغطها جميعاً مباشرة!). أما PDF فتحافظ على تنسيق المستند ثابتاً على كل الأجهزة.",
        page: None,
    },
    KbEntry {
        keywords: "open source license mit gpl apache github مفتوح المصدر رخصة",
        en: "Open-source software shares its source code publicly so anyone can inspect, improve, and contribute. MIT/Apache-2.0 allow permissive reuse with attribution, while GPL requires derivative works to stay open-source.",
        ar: "البرمجيات مفتوحة المصدر تتيح كودها للجميع للاطلاع والتطوير والمساهمة. رخصتا MIT و Apache-2.0 مرنتان وتسمحان بإعادة الاستخدام مع ذكر المصدر، بينما تشترط GPL إبقاء المشاريع المشتقة مفتوحة المصدر.",
        page: None,
    },
    KbEntry {
        keywords: "refresh rate hz fps 60hz 144hz 240hz monitor 1080p 1440p 4k التردد الفريمات دقة الشاشة",
        en: "Refresh rate (Hz) is how many times your monitor updates per second (60Hz standard, 120–240Hz ultra-smooth), while FPS is how many frames your GPU draws. Resolution (1080p, 1440p, 4K) is the pixel count.",
        ar: "معدل التحديث (Hz) هو عدد مرات تحديث الشاشة في الثانية (60Hz عادي، و 120–240Hz فائق السلاسة)، بينما FPS هو عدد الإطارات التي يرسمها كرت الشاشة، والدقة (1080p / 1440p / 4K) هي عدد البكسلات.",
        page: None,
    },
    KbEntry {
        keywords: "wifi ethernet bluetooth usbc hdmi displayport cables الفرق بين واي فاي ايثرنت كابل",
        en: "Ethernet gives the lowest latency and most stable speed compared to Wi-Fi. For displays, DisplayPort and HDMI 2.1 carry high refresh rates (144Hz+/4K), while USB-C can combine data, display, and charging in one cable.",
        ar: "كابل Ethernet يعطي أقل تأخير (Ping) وثباتاً أعلى من الواي فاي. وللشاشات يدعم DisplayPort و HDMI 2.1 الترددات العالية و 4K، بينما يجمع USB-C البيانات والصورة والشحن في كابل واحد.",
        page: None,
    },
    KbEntry {
        keywords: "cloud computing aws azure server hosting الحوسبة السحابية خادم استضافة",
        en: "Cloud computing means renting servers, storage, and databases over the internet on demand (instead of buying physical hardware), so apps scale easily and stay reachable worldwide.",
        ar: "الحوسبة السحابية تعني استئجار الخوادم والتخزين وقواعد البيانات عبر الإنترنت عند الحاجة بدلاً من شراء أجهزة فعلية، ما يتيح توسع التطبيقات بسهولة والوصول إليها من أي مكان.",
        page: None,
    },

    // --- Science, Space, Geography & Math ---
    KbEntry {
        keywords: "solar system planets earth mars sun moon galaxy space النظام الشمسي الكواكب الارض الشمس الفضاء",
        en: "Our Solar System has 8 planets orbiting the Sun: Mercury, Venus, Earth, Mars, Jupiter, Saturn, Uranus, and Neptune. Light from the Sun takes about 8 minutes and 20 seconds to reach Earth!",
        ar: "يتكون النظام الشمسي من 8 كواكب تدور حول الشمس: عطارد، الزهرة، الأرض، المريخ، المشتري، زحل، أورانوس، ونبتون. ويستغرق ضوء الشمس نحو 8 دقائق و20 ثانية ليصل إلى الأرض!",
        page: None,
    },
    KbEntry {
        keywords: "speed of light gravity physics black hole einstein سرعة الضوء الجاذبية الفيزياء الثقب الاسود",
        en: "The speed of light in a vacuum is ~299,792 km/s (about 300,000 km/s) — the universe's cosmic speed limit. Gravity curves spacetime around mass, and a black hole is where gravity is so strong that even light cannot escape.",
        ar: "سرعة الضوء في الفراغ هي نحو 299,792 كم/ثانية (قرابة 300,000 كم/ث)، وهي أقصى سرعة في الكون. الجاذبية تحني الزمكان حول الكتلة، والثقب الأسود منطقة جاذبيتها هائلة لا يفلت منها حتى الضوء.",
        page: None,
    },
    KbEntry {
        keywords: "water boiling freezing point chemistry h2o dna photosynthesis درجة غليان الماء الكيمياء البناء الضوئي",
        en: "At sea level, pure water (H₂O) freezes at 0°C (32°F) and boils at 100°C (212°F). Plants use photosynthesis to turn sunlight, water, and CO₂ into glucose and oxygen.",
        ar: "عند مستوى سطح البحر يتجمد الماء النقي (H₂O) عند 0° مئوية (32°F) ويغلي عند 100° مئوية (212°F). وتستخدم النباتات البناء الضوئي لتحويل ضوء الشمس والماء وثاني أكسيد الكربون إلى غذاء وأكسجين.",
        page: None,
    },
    KbEntry {
        keywords: "human body bones heart brain biology جسم الانسان العظام القلب الدماغ",
        en: "An adult human body has 206 bones, a heart that beats roughly 100,000 times a day, and a brain with around 86 billion neurons consuming ~20% of the body's energy.",
        ar: "يحتوي جسم الإنسان البالغ على 206 عظمات، وينبض القلب نحو 100,000 مرة يومياً، بينما يضم الدماغ قرابة 86 مليار خلية عصبية ويستهلك حوالي 20% من طاقة الجسم.",
        page: None,
    },
    KbEntry {
        keywords: "continents oceans world earth everest nile geography القارات المحيطات الجغرافيا اعلى قمة اطول نهر",
        en: "Earth has 7 continents (Asia, Africa, North America, South America, Antarctica, Europe, Oceania) and 5 oceans (Pacific, Atlantic, Indian, Southern, Arctic). Mount Everest (8,849 m) is the highest peak above sea level.",
        ar: "تضم الأرض 7 قارات (آسيا، إفريقيا، أمريكا الشمالية، أمريكا الجنوبية، القارة القطبية، أوروبا، أوقيانوسيا) و5 محيطات. وأعلى قمة جبلية هي إيفرست بارتفاع 8,849 متراً فوق سطح البحر.",
        page: None,
    },
    KbEntry {
        keywords: "utc gmt timezone time zone التوقيت العالمي غرينتش المنطقة الزمنية",
        en: "UTC (Coordinated Universal Time) is the global reference clock (formerly GMT). Local time zones are written as offsets like UTC+1 or UTC-5.",
        ar: "توقيت UTC هو المرجع الزمني العالمي (المعروف سابقاً بتوقيت غرينتش GMT)، وتُكتب المناطق الزمنية كفارق عنه مثل UTC+1 أو UTC+3.",
        page: None,
    },
    KbEntry {
        keywords: "math formula percentage area circle triangle pythagoras prime number fibonacci رياضيات معادلات مساحة الدائرة فيثاغورس النسبة المئوية",
        en: "Handy math formulas: Circle area = πr², Triangle area = ½ × base × height, Pythagoras: a² + b² = c², Percentage = (part / total) × 100. You can also type any expression directly here (like `25 * 4 + 10`) and I'll calculate it!",
        ar: "قوانين رياضية سريعة: مساحة الدائرة = πr²، مساحة المثلث = ½ × القاعدة × الارتفاع، فيثاغورس: a² + b² = c²، والنسبة المئوية = (الجزء ÷ الكل) × 100. ويمكنك كتابة أي عملية حسابية هنا مباشرة لأحسبها لك!",
        page: None,
    },
    KbEntry {
        keywords: "unit convert celsius fahrenheit km miles kg pounds cm inches تحويل الوحدات سيليزيوس فهرنهايت كيلومتر ميل",
        en: "I can convert units offline right here! Try typing things like `30 c to f`, `10 km to miles`, `70 kg to lb`, `180 cm to ft`, `2 gb to mb`, or `100 kmh to mph`.",
        ar: "أستطيع تحويل الوحدات مباشرة بدون إنترنت! جرّب مثلاً: `30 c to f` أو `10 km to miles` أو `70 kg to lb` أو `180 cm to ft` أو `2 gb to mb` أو `100 kmh to mph`.",
        page: None,
    },

    // --- Deep Smooth features ---
    KbEntry {
        keywords: "clipboard stash history copy paste ocr copy text الحافظة نسخ النص من الشاشة صور",
        en: "Smooth remembers what you copy (text, images, files) in the Clipboard panel (Win+V). Use Copy text in Quick Settings to grab text from anywhere on screen via Windows OCR, or drag screenshots straight out of the pill!",
        ar: "يحفظ Smooth تاريخ النسخ (نصوص، صور، ملفات) في لوحة الحافظة (Win+V). ويمكنك استخدام زر Copy text في الإعدادات السريعة لنسخ النص من أي صورة على الشاشة عبر OCR، أو سحب لقطات الشاشة مباشرة من الـ Pill!",
        page: Some(AgentPage::Clips),
    },
    KbEntry {
        keywords: "colour color picker eyedropper hex rgb screen لاقط الالوان استخراج اللون",
        en: "Click Colour picker in Quick Settings (or search \"Colour picker\" in Start) to sample any pixel colour on your screen and copy its HEX code straight to your clipboard.",
        ar: "اضغط على Colour picker في الإعدادات السريعة (أو ابحث عنه في Start) لالتقاط لون أي بكسل على الشاشة ونسخ رمز HEX الخاص به مباشرة للحافظة.",
        page: Some(AgentPage::Quick),
    },
    KbEntry {
        keywords: "hide windows banners duplicate notifications pill otp login code اخفاء اشعارات ويندوز المكررة رموز التحقق",
        en: "Smooth automatically hides duplicate native Windows toast banners while displaying notifications in its own pill and detecting one-time login codes (OTP) for 1-click copy. Toggle this in Settings → Notifications.",
        ar: "يُخفي Smooth إشعارات Windows المكررة تلقائياً بينما يعرض الإشعارات في الـ Pill الخاصة به، كما يلتقط رموز التحقق (OTP) لنسخها بضغطة واحدة. يمكنك التحكم بهذا من Settings → Notifications.",
        page: Some(AgentPage::SettingsGeneral),
    },
    KbEntry {
        keywords: "glass theme accent colour wallpaper dark light appearance الزجاج المظهر اللون الخلفية داكن فاتح",
        en: "Customize Smooth's look in Settings → Appearance: pick Dark, Light, or Auto theme, choose Live/Wallpaper/Solid glass, adjust tint opacity, or let the accent colour adapt to your wallpaper or album cover.",
        ar: "خصّص مظهر Smooth من Settings → Appearance: اختر الوضع الداكن أو الفاتح أو التلقائي، نوع الزجاج (حي/خلفية/صلب)، درجة الشفافية، أو اجعل اللون يتكيف مع خلفيتك أو غلاف الموسيقى.",
        page: Some(AgentPage::SettingsLook),
    },
    KbEntry {
        keywords: "alt+tab window switcher live preview filter close مبدل النوافذ معاينة حية",
        en: "Smooth's Alt+Tab switcher shows live window thumbnails. While holding Alt, start typing to filter open windows or press Delete to close the selected window directly.",
        ar: "يعرض مبدّل النوافذ Alt+Tab في Smooth معاينات حية لكل نافذة. أثناء الضغط يمكنك البدء بالكتابة لتصفية النوافذ المفتوحة أو ضغط Delete لإغلاق النافذة المحددة مباشرة.",
        page: Some(AgentPage::SettingsKeys),
    },
    KbEntry {
        keywords: "start search shortcuts yt gh wiki maps so crates البحث في ابدأ اختصارات البحث",
        en: "In Smooth's Start search (press Win), type `yt lofi` (YouTube), `gh rust` (GitHub), `wiki moon` (Wikipedia), `maps cairo` (Google Maps), `timer 10` (countdown), or any math expression like `25*4`!",
        ar: "في بحث Start داخل Smooth (اضغط Win)، اكتب `yt lofi` للبحث في يوتيوب، `gh rust` في GitHub، `wiki` في ويكيبيديا، `maps` في الخرائط، `timer 10` لمؤقت، أو أي عملية حسابية مباشرة!",
        page: Some(AgentPage::SettingsGeneral),
    },
    KbEntry {
        keywords: "system tray pins hidden icons background apps ايقونات الخلفية تثبيت التراي",
        en: "Open the tray overflow in Quick Settings (or press Win+B) to see background apps, and right-click any icon to pin or unpin it directly onto Smooth's Tray island.",
        ar: "افتح أيقونات الخلفية من الإعدادات السريعة (أو اضغط Win+B) وانقر بالزر الأيمن على أي أيقونة لتثبيتها أو إلغاء تثبيتها مباشرة على شريط Smooth.",
        page: Some(AgentPage::Quick),
    },

    // --- Windows 11 & Hardware troubleshooting ---
    KbEntry {
        keywords: "no sound audio fix speakers headphones microphone لا يوجد صوت اصلاح الصوت السماعات",
        en: "No sound on Windows 11? First check Quick Settings → Sound to pick the right output device and ensure the app isn't muted in the per-app volume mixer. If still silent, restart the 'Windows Audio' service or reinstall audio drivers.",
        ar: "لا يوجد صوت في Windows 11؟ تحقق أولاً من الإعدادات السريعة ← الصوت لاختيار السماعة الصحيحة والتأكد من عدم كتم التطبيق في مازج الصوت، وإن استمرت المشكلة أعد تشغيل خدمة Windows Audio أو حدّث تعريف الصوت.",
        page: Some(AgentPage::Quick),
    },
    KbEntry {
        keywords: "bluetooth not connecting pair headphones fix مشكلة البلوتوث اقتران سماعة",
        en: "Bluetooth pairing tips: toggle Bluetooth off/on in Quick Settings, put the device in pairing mode (hold power/pair button until LED blinks), remove old stale pairings in Windows Bluetooth settings, and reconnect.",
        ar: "لحل مشاكل البلوتوث: أوقف البلوتوث ثم أعد تشغيله من الإعدادات السريعة، ضع السماعة في وضع الاقتران، احذف الاقتران القديم من إعدادات Windows ثم أعد الربط من جديد.",
        page: Some(AgentPage::Quick),
    },
    KbEntry {
        keywords: "battery life laptop save power draining fast عمر البطارية توفير الطاقة شحن اللابتوب",
        en: "To extend laptop battery life: lower screen brightness, switch Power mode to Best power efficiency, limit background startup apps, use Dark mode on OLED screens, and keep charge between 20% and 80% when possible.",
        ar: "لإطالة عمر بطارية اللابتوب: خفّض السطوع، اختر وضع توفير الطاقة (Best power efficiency)، قلّل برامج الإقلاع بالخلفية، استخدم الوضع الداكن على شاشات OLED، وحافظ على الشحن بين 20% و80% قدر الإمكان.",
        page: Some(AgentPage::Quick),
    },
    KbEntry {
        keywords: "overheating hot laptop fan loud cpu temperature thermal throttling حرارة الجهاز المروحة عالية سخونة",
        en: "High PC temperatures or loud fans usually come from dust in vents, blocked airflow, dried thermal paste, or a runaway background process. Check top CPU processes, elevate laptop airflow, and clean dust vents gently.",
        ar: "ارتفاع حرارة الحاسوب وصوت المروحة العالي سببه غالباً تراكم الغبار في فتحات التهوية أو انسداد تدفق الهواء أو جفاف المعجون الحراري أو برنامج يستهلك المعالج. تحقق من أعلى التطبيقات استهلاكاً للمعالج ونظّف فتحات التهوية.",
        page: None,
    },
    KbEntry {
        keywords: "dual monitor second screen extend duplicate win+p projection شاشة ثانية تمديد تكرار الشاشات",
        en: "Press Win+P (or use Project in Quick Settings) to switch between PC screen only, Duplicate, Extend, and Second screen only. In Windows Display Settings, drag monitor boxes to match their physical desk order.",
        ar: "اضغط Win+P (أو زر Project في الإعدادات السريعة) للتبديل بين شاشة الحاسوب فقط، التكرار، التمديد، أو الشاشة الثانية فقط. ومن إعدادات العرض في Windows يمكنك ترتيب موقع الشاشتين بالسحب.",
        page: Some(AgentPage::Quick),
    },
    KbEntry {
        keywords: "ssd hdd nvme storage difference speed hard drive الفرق بين الهاردسك",
        en: "HDDs use spinning magnetic platters (cheap per TB, slower); SATA SSDs use flash memory (~5× faster); NVMe M.2 SSDs connect over PCIe (up to 10–15× faster than SATA) for instant Windows boot and game loading.",
        ar: "قرص HDD ميكانيكي بأسطوانات دوارة (رخيص وأبطأ)؛ قرص SATA SSD بذاكرة فلاش (أسرع بنحو 5 أضعاف)؛ و NVMe M.2 SSD يتصل مباشرة عبر PCIe ليعطي سرعات هائلة في الإقلاع وتحميل البرامج والألعاب.",
        page: None,
    },
    KbEntry {
        keywords: "bios uefi secure boot tpm windows 11 boot menu البيوس اقلاع",
        en: "UEFI is the modern replacement for legacy BIOS that initializes hardware before Windows loads. Windows 11 requires UEFI, Secure Boot, and TPM 2.0. Hold Shift while clicking Restart → Troubleshoot → UEFI Firmware Settings to enter it safely.",
        ar: "UEFI هو البديل الحديث لـ BIOS ويهيّئ العتاد قبل إقلاع Windows. يتطلب Windows 11 تفعيل UEFI و Secure Boot و TPM 2.0. وللدخول إليه بأمان اضغط Shift أثناء اختيار Restart ثم Troubleshoot ← UEFI Firmware Settings.",
        page: None,
    },
    KbEntry {
        keywords: "drivers gpu nvidia amd intel update تعريفات كرت الشاشة تحديث",
        en: "Keep GPU drivers updated via NVIDIA App, AMD Adrenalin, or Intel Driver & Support Assistant for best game performance and stability. Avoid third-party 'driver booster' apps — Windows Update handles most other drivers safely.",
        ar: "حدّث تعريف كرت الشاشة من المصدر الرسمي فقط (NVIDIA أو AMD أو Intel) لأفضل أداء وثبات، وتجنب برامج تحديث التعريفات المشبوهة لأن Windows Update يعتني بأغلب التعريفات الأخرى بأمان.",
        page: None,
    },
    KbEntry {
        keywords: "safe mode windows recovery troubleshoot الوضع الامن اصلاح ويندوز",
        en: "To boot Windows 11 into Safe Mode: hold Shift while clicking Restart → Troubleshoot → Advanced options → Startup Settings → Restart, then press 4 (Safe Mode) or 5 (Safe Mode with Networking).",
        ar: "للدخول إلى الوضع الآمن (Safe Mode) في Windows 11: اضغط مع الاستمرار على Shift أثناء النقر على Restart، ثم Troubleshoot ← Advanced options ← Startup Settings ← Restart، واضغط 4 للوضع الآمن.",
        page: None,
    },

    // --- Programming, Frameworks, Architecture & DevOps ---
    KbEntry {
        keywords: "java jvm spring boot language لغة جافا",
        en: "Java is a strongly typed, cross-platform language running on the JVM (\"write once, run anywhere\"), widely used for enterprise backends (Spring Boot), Android apps, and large distributed systems.",
        ar: "Java لغة برمجة قوية الأنواع تعمل على الآلة الافتراضية JVM عبر مختلف الأنظمة، وتُستخدم بكثرة في الأنظمة الخلفية للمؤسسات (Spring Boot) وتطبيقات Android والأنظمة الموزعة.",
        page: None,
    },
    KbEntry {
        keywords: "csharp c# dotnet .net unity game dev لغة سي شارب دوت نت يونيتي",
        en: "C# is Microsoft's modern object-oriented language on the .NET platform — popular for desktop apps, ASP.NET web APIs, cloud services, and Unity game development.",
        ar: "C# هي لغة برمجة حديثة من مايكروسوفت تعمل على منصة .NET، وشائعة جداً في تطبيقات سطح المكتب وخوادم الويب ASP.NET وتطوير الألعاب بمحرك Unity.",
        page: None,
    },
    KbEntry {
        keywords: "go golang goroutine concurrency backend لغة غو",
        en: "Go (Golang) is a fast, compiled language designed by Google for simplicity and concurrency. Lightweight goroutines and channels make it a top choice for cloud infrastructure, CLIs, and microservices.",
        ar: "Go (Golang) لغة برمجة سريعة وبسيطة طوّرتها Google، تتميز بدعم ممتاز للتزامن عبر الـ Goroutines والـ Channels، وتُستخدم بقوة في الخوادم السحابية وأدوات الطرفية والخدمات المصغّرة.",
        page: None,
    },
    KbEntry {
        keywords: "php laravel web backend server لغة بي اتش بي لارافيل",
        en: "PHP is a widely deployed server-side web language powering WordPress and modern full-stack frameworks like Laravel, making rapid web API and site development straightforward.",
        ar: "PHP لغة برمجة خلفية واسعة الانتشار للويب، تشغّل WordPress وأطر عمل حديثة مثل Laravel لبناء المواقع والأنظمة بسرعة وكفاءة.",
        page: None,
    },
    KbEntry {
        keywords: "react nextjs vue angular frontend framework رياكت نكست فيو واجهات",
        en: "React, Vue, and Angular are component-based frontend frameworks for building reactive web UIs. Next.js builds on React with server-side rendering (SSR), routing, and full-stack API routes.",
        ar: "React و Vue و Angular أطر عمل مبنية على المكوّنات لبناء واجهات ويب تفاعلية. ويضيف Next.js فوق React ميزات التصيير من الخادم (SSR) والتوجيه وبناء تطبيقات كاملة.",
        page: None,
    },
    KbEntry {
        keywords: "flutter react native swift kotlin mobile app android ios تطوير تطبيقات الهاتف اندرويد",
        en: "For mobile apps: Kotlin (Android) and Swift (iOS) are the native languages, while Flutter (Dart) and React Native (JS/TS) let you ship one shared codebase to both Android and iOS.",
        ar: "لتطوير تطبيقات الهاتف: Kotlin هي اللغة الأساسية لـ Android و Swift لـ iOS، بينما يتيح لك Flutter (بلغة Dart) و React Native بناء التطبيق للاثنين معاً بكود واحد.",
        page: None,
    },
    KbEntry {
        keywords: "json yaml toml xml config data format صيغ البيانات ملفات الاعدادات",
        en: "Common structured data formats: JSON is universal for web APIs; YAML uses indentation (popular in Docker/CI); TOML is clean and human-friendly for config files (used by Rust Cargo and Smooth!); XML is verbose and tag-based.",
        ar: "أشهر صيغ البيانات: JSON هي المعيار الأول للـ APIs؛ YAML تعتمد على المسافات (شائعة في Docker و CI)؛ TOML بسيطة وواضحة لملفات الإعدادات (تُستخدم في Rust و Smooth!)؛ و XML تعتمد على الوسوم.",
        page: None,
    },
    KbEntry {
        keywords: "regex regular expression pattern match تعبيرات نمطية بحث نصوص",
        en: "Regular Expressions (Regex) match text patterns concisely: `\\d` digit, `\\w` word char, `+` one or more, `*` zero or more, `^` start, `$` end, and `[a-z]` character range.",
        ar: "التعبيرات النمطية (Regex) تُستخدم للبحث والمطابقة داخل النصوص بدقة: `\\d` للأرقام، `\\w` للحروف، `+` مرة أو أكثر، `*` صفر أو أكثر، `^` بداية السطر، و `$` نهايته.",
        page: None,
    },
    KbEntry {
        keywords: "websocket http realtime chat streaming sse ويب سوكت اتصال فوري",
        en: "HTTP follows request → response. Server-Sent Events (SSE) stream one-way server updates (used by AI chat streaming), while WebSockets open a persistent two-way channel for real-time chat, games, and live tickers.",
        ar: "بروتوكول HTTP يعتمد على طلب ثم رد؛ بينما يتيح SSE بثّ التحديثات باتجاه واحد من الخادم (مثل بث ردود الذكاء الاصطناعي)، وتفتح WebSockets قناة ثنائية الاتجاه مستمرة للدردشة الفورية والألعاب.",
        page: None,
    },
    KbEntry {
        keywords: "jwt oauth authentication login password hash bcrypt المصادقة تسجيل الدخول تشفير",
        en: "Never store plaintext passwords — hash them with Argon2 or bcrypt. For web auth, Sessions store state server-side via HTTP-only cookies, JWTs carry signed stateless tokens, and OAuth2 delegates sign-in safely (e.g. 'Sign in with GitHub').",
        ar: "لا تُخزَّن كلمات المرور كنص صريح أبداً بل تُشفّر بدوال تجزئة مثل Argon2 أو bcrypt. وللمصادقة تُستخدم الجلسات (Sessions) عبر كوكيز آمنة، أو رموز JWT الموقّعة، أو OAuth2 لتسجيل الدخول عبر مزوّد موثوق.",
        page: None,
    },
    KbEntry {
        keywords: "debugging bug fix stack trace error message تصحيح الاخطاء برمجة",
        en: "Effective debugging steps: read the exact error message and line number first, reproduce the bug reliably in the smallest case, inspect assumptions with logs/breakpoints, and write a test that fails before your fix and passes after.",
        ar: "أفضل خطوات تصحيح الأخطاء (Debugging): اقرأ نص الخطأ ورقم السطر بعناية أولاً، أعد إنتاج المشكلة بأبسط مثال ممكن، راقب القيم الفعلية بدل الافتراض، ثم أضف اختباراً يفشل قبل الإصلاح وينجح بعده.",
        page: None,
    },
    KbEntry {
        keywords: "design patterns singleton observer mvc solid clean code انماط التصميم كود نظيف",
        en: "Clean code basics: keep functions small with one clear job, choose descriptive names, separate pure logic from I/O/UI, and apply patterns (like Observer, Strategy, or State) only when they simplify real complexity.",
        ar: "أساسيات الكود النظيف: اجعل كل دالة قصيرة وذات مسؤولية واحدة واضحة، اختر أسماء معبّرة، افصل المنطق البرمجي الصافي عن الواجهة والنظام، واستخدم أنماط التصميم فقط عندما تبسّط التعقيد فعلاً.",
        page: None,
    },
    KbEntry {
        keywords: "ci cd github actions pipeline automated tests التكامل المستمر اختبارات تلقائية",
        en: "CI/CD (Continuous Integration / Delivery) runs formatting, linting, tests, and builds automatically on every Git push or Pull Request (e.g. via GitHub Actions) so broken code never reaches main.",
        ar: "التكامل والتسليم المستمر (CI/CD) يشغّل الفحص والاختبارات والبناء تلقائياً عند كل Push أو Pull Request (مثل GitHub Actions) لضمان عدم وصول كود معطوب إلى الفرع الرئيسي.",
        page: None,
    },
    KbEntry {
        keywords: "data structures stack queue linked list tree graph hash table هياكل البيانات",
        en: "Key data structures: Array (fast indexed access), Hash Table (O(1) key lookup), Stack (LIFO — undo history), Queue (FIFO — task scheduling), Tree (hierarchical search), and Graph (networks & shortest paths).",
        ar: "أهم هياكل البيانات: المصفوفة (وصول فوري بالفهرس)، جدول التجزئة Hash Table (بحث سريع O(1))، المكدس Stack (آخر من يدخل أول من يخرج — مثل التراجع Undo)، الطابور Queue، الأشجار، والرسوم البيانية (Graphs).",
        page: None,
    },
    KbEntry {
        keywords: "recursion dynamic programming memoization dfs bfs خوارزميات العودية البرمجة الديناميكية",
        en: "Recursion solves a problem by breaking it into smaller copies of itself (always needing a base case!). Dynamic Programming caches overlapping sub-results (memoization/tabulation) to turn exponential time into polynomial time.",
        ar: "العودية (Recursion) تحل المشكلة بتقسيمها إلى نسخ أصغر من نفسها مع شرط توقف واضح، بينما تحفظ البرمجة الديناميكية (Dynamic Programming) نتائج المسائل الفرعية المتكررة لتسريع الحل بشكل هائل.",
        page: None,
    },

    // --- Modern AI & Local LLMs ---
    KbEntry {
        keywords: "prompt engineering better ai prompts tips هندسة الاوامر كتابة برومبت",
        en: "Tips for stronger AI prompts: state the goal clearly, provide context & constraints (format, length, language), show 1–2 examples of what good output looks like, and break big tasks into clear steps.",
        ar: "للحصول على نتائج أفضل من الذكاء الاصطناعي: حدّد الهدف بوضوح، أضف السياق والقيود (الشكل والطول واللغة)، أعطِ مثالاً أو اثنين للنتيجة المطلوبة، وقسّم المهام الكبيرة إلى خطوات متتابعة.",
        page: None,
    },
    KbEntry {
        keywords: "quantization gguf vram local llm parameters 7b 8b ollama كم رام يحتاج نموذج محلي",
        en: "Rule of thumb for running local LLMs (Q4 quantization via Ollama/LM Studio): a 3B model needs ~2.5 GB RAM/VRAM, a 7B–8B model needs ~5–6 GB, and a 14B model needs ~9–10 GB. More VRAM = faster tokens/sec!",
        ar: "قاعدة سريعة لتشغيل النماذج المحلية (بدقة Q4 عبر Ollama أو LM Studio): نموذج 3B يحتاج ~2.5 GB من الذاكرة، نموذج 7B–8B يحتاج ~5–6 GB، ونموذج 14B يحتاج ~9–10 GB. وكلما زادت ذاكرة كرت الشاشة (VRAM) زادت السرعة!",
        page: Some(AgentPage::SettingsAi),
    },
    KbEntry {
        keywords: "tokens context window llm hallucination fine tuning التوكنز نافذة السياق هلوسة",
        en: "LLMs read text in chunks called tokens (~0.75 English words, or 1–3 Arabic chars per token). The context window is how many tokens fit in memory at once. RAG grounds answers in real documents to reduce hallucinations.",
        ar: "تقسّم النماذج اللغوية النص إلى وحدات تسمى Tokens، وتحدّد نافذة السياق (Context Window) حجم النص الذي يستطيع النموذج تذكّره دفعة واحدة، بينما تقلّل تقنية RAG الهلوسة بربط الإجابة بمصادر حقيقية.",
        page: None,
    },
    KbEntry {
        keywords: "ai agent tool calling automation autonomous الوكيل الذكي استدعاء الادوات",
        en: "An AI Agent goes beyond chatting by deciding which tools or actions to call (opening apps, toggling settings, searching files, running code) and observing the result — just like my built-in Smooth Agent!",
        ar: "الوكيل الذكي (AI Agent) لا يكتفي بالكلام بل يختار الأدوات وينفذ الأوامر مباشرة (فتح تطبيقات، تعديل إعدادات، البحث، تشغيل كود) — تماماً مثل وكيل Smooth المدمج معي الآن!",
        page: None,
    },
    KbEntry {
        keywords: "quantum computing qubit blockchain crypto الحوسبة الكمية البلوكتشين",
        en: "Quantum computers use qubits (superposition & entanglement) to tackle specialized physics, chemistry, and optimization problems. Blockchain is a distributed append-only ledger verified cryptographically across peers.",
        ar: "الحواسيب الكمية تستخدم الـ Qubits لمعالجة مسائل معقدة جداً في الفيزياء والكيمياء والتحسين، بينما الـ Blockchain سجل رقمي موزع ومشفّر لا يمكن تعديل بياناته السابقة بسهولة.",
        page: None,
    },

    // --- Science, World, History, Finance & Everyday Knowledge ---
    KbEntry {
        keywords: "atom molecule periodic table elements hydrogen oxygen carbon الذرة الجدول الدوري الكيمياء العناصر",
        en: "Everything physical is made of atoms (protons, neutrons, electrons). The periodic table lists 118 elements — Hydrogen (H) is the lightest and most abundant in the universe, while Carbon (C) is the backbone of organic life.",
        ar: "تتكوّن كل المادة من ذرات (بروتونات ونيوترونات وإلكترونات). ويضم الجدول الدوري 118 عنصراً؛ الهيدروجين (H) هو الأخف والأكثر وفرة في الكون، والكربون (C) هو أساس الحياة العضوية.",
        page: None,
    },
    KbEntry {
        keywords: "electricity volt amp watt ohm power physics الكهرباء الفولت الامبير الواط",
        en: "Electricity made simple: Voltage (V) is the electrical pressure, Current (A / Amps) is the flow rate, Resistance (Ω) opposes flow (V = I × R), and Power in Watts is W = V × A.",
        ar: "الكهرباء ببساطة: الجهد (الفولت V) هو ضغط الكهرباء، التيار (الأمبير A) هو معدل التدفق، المقاومة (الأوم Ω) تعيق التدفق (V = I × R)، والقدرة بالواط هي W = V × A.",
        page: None,
    },
    KbEntry {
        keywords: "seasons summer winter earth tilt axis eclipse moon الفصول الاربعة الصيف الشتاء الكسوف القمر",
        en: "Earth's seasons happen because its axis is tilted 23.5° as it orbits the Sun — NOT because of distance! When the Northern Hemisphere tilts toward the Sun, it's summer there and winter in the Southern Hemisphere.",
        ar: "تحدث الفصول الأربعة بسبب ميل محور الأرض بمقدار 23.5° أثناء دورانها حول الشمس وليس بسبب قربها أو بعدها عنها؛ فعندما يميل النصف الشمالي نحو الشمس يكون الصيف هناك والشتاء في النصف الجنوبي.",
        page: None,
    },
    KbEntry {
        keywords: "speed of sound mach thunder lightning echo سرعة الصوت الرعد البرق",
        en: "Sound travels at ~343 m/s (1,235 km/h) in air — nearly a million times slower than light! That's why you see lightning first: divide the seconds until thunder by 3 to estimate distance in kilometers.",
        ar: "تبلغ سرعة الصوت في الهواء نحو 343 م/ث (1,235 كم/س)، أي أبطأ من الضوء بمليون مرة تقريباً! لذلك نرى البرق قبل سماع الرعد، وبقسمة عدد الثواني بينهما على 3 تعرف المسافة بالكيلومتر تقريباً.",
        page: None,
    },
    KbEntry {
        keywords: "countries world population languages earth age كم دولة في العالم عدد السكان اللغات عمر الارض",
        en: "Earth is ~4.5 billion years old, home to over 8 billion people across 195 recognized countries and more than 7,000 living languages (with English, Mandarin, Hindi, Spanish, French, and Arabic among the most widely spoken).",
        ar: "يقدّر عمر الأرض بنحو 4.5 مليار سنة، ويعيش عليها أكثر من 8 مليارات إنسان في 195 دولة معترفاً بها يتحدثون أكثر من 7,000 لغة حية (ومن أكثرها انتشاراً الإنجليزية والصينية والهندية والإسبانية والفرنسية والعربية).",
        page: None,
    },
    KbEntry {
        keywords: "longest river nile amazon largest desert sahara ocean اطول نهر النيل الامازون اكبر صحراء محيط",
        en: "Geography highlights: the Nile (~6,650 km) and Amazon (~6,400 km) are Earth's longest rivers; the Pacific is the largest and deepest ocean (Mariana Trench ~11 km deep); the Sahara is the largest hot desert.",
        ar: "حقائق جغرافية: النيل (~6,650 كم) والأمازون (~6,400 كم) هما أطول أنهار العالم؛ المحيط الهادئ هو الأكبر والأعمق (خندق ماريانا بعمق ~11 كم)؛ والصحراء الكبرى هي أكبر صحراء حارة.",
        page: None,
    },
    KbEntry {
        keywords: "chess rules pieces king queen checkmate الشطرنج قواعد اللعب",
        en: "In chess, each side starts with 16 pieces (1 King, 1 Queen, 2 Rooks, 2 Bishops, 2 Knights, 8 Pawns). The goal is checkmate — trapping the opponent's King with no legal escape. Key opening rules: control the center, develop pieces, castle early!",
        ar: "في الشطرنج يبدأ كل لاعب بـ 16 قطعة (ملك، وزير، قلعتان، فيلان، حصانان، 8 بيادق) والهدف هو «كش مات». أهم قواعد الافتتاح: السيطرة على الوسط، نشر القطع بسرعة، والتبييت مبكراً لحماية الملك!",
        page: None,
    },
    KbEntry {
        keywords: "photography iso aperture shutter speed camera التصوير الفوتوغرافي الكاميرا فتحة العدسة",
        en: "The exposure triangle in photography: Aperture (f-stop) controls depth of field & blur, Shutter Speed freezes or blurs motion, and ISO boosts sensor sensitivity (higher ISO = brighter but more grain/noise).",
        ar: "مثلث التعريض في التصوير: فتحة العدسة (Aperture) تتحكم بالعزل والعمق، سرعة الغالق (Shutter Speed) تجمّد الحركة أو تُظهر أثرها، و ISO يرفع حساسية الإضاءة (لكن رفعه كثيراً يزيد التشويش).",
        page: None,
    },
    KbEntry {
        keywords: "budget 50 30 20 saving investing compound interest inflation الميزانية الادخار الاستثمار الفائدة المركبة التضخم",
        en: "Personal finance basics: the 50/30/20 rule budgets 50% for needs, 30% for wants, and 20% for savings/investing. Build an emergency fund (3–6 months of expenses) first, and remember inflation erodes idle cash over time.",
        ar: "أساسيات الإدارة المالية: قاعدة 50/30/20 تقسّم الدخل إلى 50% للضروريات، 30% للرغبات، و20% للادخار والاستثمار. ابدأ دائماً بصندوق طوارئ يغطي 3 إلى 6 أشهر من المصاريف، وتذكّر أن التضخم يُضعف قيمة النقد الراكد.",
        page: None,
    },
    KbEntry {
        keywords: "exercise workout fitness walking health protein nutrition الرياضة التمرين الصحة البروتين التغذية",
        en: "Simple health fundamentals: aim for 150 minutes/week of moderate movement (even brisk walking counts!), 2+ strength sessions, plenty of water, whole foods with enough protein and fiber, and consistent sleep.",
        ar: "أساسيات الصحة واللياقة: استهدف 150 دقيقة أسبوعياً من النشاط البدني (حتى المشي السريع ممتاز!) مع تمارين مقاومة مرتين أسبوعياً، شرب ماء كافٍ، غذاء متوازن غني بالبروتين والألياف، ونوم منتظم.",
        page: None,
    },
    KbEntry {
        keywords: "coffee caffeine tea focus energy القهوة الكافيين الشاي الطاقة",
        en: "Caffeine blocks adenosine (sleepiness) receptors, peaking ~30–60 minutes after a cup and staying in your system with a ~5-hour half-life — so avoiding coffee within 6–8 hours of bedtime protects deep sleep.",
        ar: "يعمل الكافيين على إغلاق مستقبلات النعاس في الدماغ، ويصل ذروته بعد 30–60 دقيقة ويبقى نصفه في الجسم قرابة 5 ساعات؛ لذا يفضّل تجنب القهوة قبل النوم بـ 6 إلى 8 ساعات للحفاظ على جودة نومك.",
        page: None,
    },
];
