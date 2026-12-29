# Power

[English](../../README.md) | [Bahasa Indonesia](README.id.md) | [Deutsch](README.de.md) | [Español](README.es.md) | [Français](README.fr.md) | [Português (Brasil)](README.pt-BR.md) | [Русский](README.ru.md) | **العربية** | [हिन्दी](README.hi.md) | [简体中文](README.zh-CN.md) | [日本語](README.ja.md) | [한국어](README.ko.md)

<div dir="rtl">

> هذه ترجمة. عند وجود اختلاف، يُعتمد [ملف README الإنجليزي](../../README.md).

‏Power مساعد صوتي لنظام Windows 11 مكتوب بلغة Rust. قل "hey Power" ليفتح التطبيقات والمجلدات والملفات، ويبحث في الويب، ويقرأ الشاشة، وينقر، ويكتب، وينفّذ الأوامر، ويضبط التذكيرات. يجيب بصوت مسموع، وتظهر معه كرة ثلاثية الأبعاد (هولوغرام) على سطح المكتب.

يعمل التعرّف على الكلام وتوليده على حاسوبك. ويمكن تشغيل النموذج اللغوي عليه أيضًا، أو استخدام أي مزوّد يوفّر واجهة برمجية متوافقة مع OpenAI.

**اللغات المنطوقة:** الإنجليزية، ويمكن إضافة الإندونيسية أو الصينية (الماندرين). الأوامر الصوتية بلغات أخرى، ومنها العربية، غير مدعومة.

## المحتويات

- [الإمكانات](#الإمكانات)
- [المتطلبات](#المتطلبات)
- [التثبيت](#التثبيت)
- [الإعدادات](#الإعدادات)
- [الاستخدام](#الاستخدام)
- [تطبيق الهاتف](#تطبيق-الهاتف)
- [طريقة العمل](#طريقة-العمل)
- [الأمان والخصوصية](#الأمان-والخصوصية)
- [استكشاف الأخطاء وإصلاحها](#استكشاف-الأخطاء-وإصلاحها)
- [التطوير والمساهمة](#التطوير-والمساهمة)
- [الفريق](#الفريق)
- [الترخيص](#الترخيص)

## الإمكانات

| المجال | أمثلة على ما يمكن قوله |
|---|---|
| التطبيقات والمجلدات والملفات | <span dir="ltr">"Open Microsoft Word", "open the projects folder", "open the file budget 2026"</span> |
| المتصفح والشاشة | <span dir="ltr">"Search for train tickets", "click Sign in", "close the YouTube tab"</span> |
| النوافذ ومستوى الصوت والسطوع | <span dir="ltr">"Switch to Chrome", "set the volume to 50%", "dim the screen"</span> |
| الموسيقى والطقس والأسئلة | <span dir="ltr">"Play the song Bohemian Rhapsody", "will it rain tomorrow?"</span> |
| إجابات سريعة | <span dir="ltr">"What is 15% of 240?", "how many rupiah is 100 dollars?", "what time is it in Tokyo?"</span> |
| التذكيرات والقوائم والملاحظات | <span dir="ltr">"Remind me at 7 pm to call the bank", "add milk to the shopping list", "what's on my agenda today?"</span> |
| ‏Power نفسه | <span dir="ltr">"Change color to blue", "open your settings", "go to sleep"</span> |

يشرح [دليل المستخدم](../GUIDE.md) (بالإنجليزية) كل ذلك بالتفصيل.

## المتطلبات

- نظام Windows 11.
- ‏[Rust](https://www.rust-lang.org/tools/install) بالإصدار 1.95 أو أحدث، لبناء Power.
- معالج رسوميات من NVIDIA لتشغيل إصدار CUDA من whisper.cpp. اختُبر Power على معالج رسوميات بذاكرة <span dir="ltr">6 GB</span> يتشاركه التعرّف على الكلام ونموذج لغوي محلي.
- نموذج لغوي يدعم استدعاء الأدوات والصور، على هذا الحاسوب أو لدى مزوّد. ويمكن تخصيص نموذج منفصل لقراءة الشاشة.

## التثبيت

الطريقة السريعة: نفّذ الخطوة 1 من القسم 3، ثم شغّل <code dir="ltr">cargo run --release -- setup</code>. يسألك الأمر أولًا، ثم ينزّل ما يصفه القسمان 1 و2 ويتحقق منه.

### 1. التعرّف على الكلام

1. نزّل <code dir="ltr">whisper-bin-win-cuda-12.4.0-x64.zip</code> من إصدار whisper.cpp ذي الوسم [<code dir="ltr">b5907</code>](https://github.com/ggml-org/whisper.cpp/releases/tag/b5907)، وفك ضغطه في <code dir="ltr">%LOCALAPPDATA%\power-whisper\bin</code>.
2. ضع أحد [نماذج Whisper](https://huggingface.co/ggerganov/whisper.cpp/tree/main) التالية في <code dir="ltr">%LOCALAPPDATA%\power-whisper\models</code>. إذا وُجد كلاهما، يستخدم Power النموذج الأكبر.

   | النموذج | ذاكرة معالج الرسوميات | الأوامر الصحيحة: الإندونيسية | الأوامر الصحيحة: الإنجليزية |
   |---|---:|---:|---:|
   | <code dir="ltr">ggml-large-v3-turbo-q5_0.bin</code> | <span dir="ltr">0.9 GB</span> | <span dir="ltr">89 / 108</span> | <span dir="ltr">56 / 60</span> |
   | <code dir="ltr">ggml-large-v3-q5_0.bin</code> | <span dir="ltr">1.7 GB</span> | <span dir="ltr">96 / 108</span> | <span dir="ltr">59 / 60</span> |

   كانت الأوامر قصيرة ونطقتها أصوات اصطناعية، مع إضافة صدى وضوضاء.
3. اختياري: ضع [<code dir="ltr">smart-turn-v3.2-cpu.onnx</code>](https://huggingface.co/pipecat-ai/smart-turn-v3) (بحجم <span dir="ltr">8 MB</span>، ورخصة BSD 2-clause) في مجلد <code dir="ltr">models</code> نفسه. يتيح ذلك لـ Power أن يميّز ما إذا كانت الجملة قد انتهت، وأن ينتظر عندما تتوقف للتفكير.

### 2. الصوت

يستخدم Power أول صوت يجده مما يلي:

1. ‏Supertonic 3، وهو الوحيد بين الثلاثة المُعَدّ للإندونيسية. فك ضغط <code dir="ltr">sherpa-onnx-supertonic-3-tts-int8-2026-05-11</code> (من إصدار sherpa-onnx ذي الوسم [<code dir="ltr">tts-models</code>](https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models)) في <code dir="ltr">%LOCALAPPDATA%\power-voice</code>.
2. ‏[Pocket TTS](https://github.com/kyutai-labs/pocket-tts) (<code dir="ltr">alba</code>). فك ضغط إصدار Windows (v4.0.1) في مجلد داخل <code dir="ltr">%LOCALAPPDATA%\power-voice\pocket</code>. عند التشغيل الأول يُنزَّل النموذج من Hugging Face.
3. صوت Windows المدمج، ولا يحتاج إلى إعداد.

عند ضبط <code dir="ltr">POWER_VOICE</code> يبقى صوت Pocket TTS المحدد للإنجليزية، ويقتصر Supertonic على الإندونيسية. وللصينية صوت خاص بها؛ راجع [دليل المستخدم](../GUIDE.md#mandarin).

### 3. ‏Power

1. استنسخ هذا المستودع، وانسخ <code dir="ltr">.env.example</code> إلى <code dir="ltr">.env</code>، ثم املأ [الإعدادات](#الإعدادات).
2. نفّذ <code dir="ltr">cargo run --release -- run</code>.
3. قل "hey Power" ثم اذكر طلبك.

لتشغيل Power عند كل تسجيل دخول، نفّذ <code dir="ltr">cargo run --release -- autostart on</code>. يثبّت هذا الأمر نسخة في <code dir="ltr">%LOCALAPPDATA%\power</code> تظل تقرأ <code dir="ltr">.env</code> من مجلد المشروع، لذا أبقِ المجلد في مكانه.

## الإعدادات

يقرأ Power الإعدادات التالية من <code dir="ltr">.env</code>:

| الإعداد | الغرض |
|---|---|
| <code dir="ltr">POWER_API_BASE</code> | عنوان الواجهة البرمجية المتوافقة مع OpenAI |
| <code dir="ltr">POWER_API_KEY</code> | مفتاح تلك الواجهة؛ ولنموذج على هذا الحاسوب تكفي أي قيمة، مثل <code dir="ltr">local</code> |
| <code dir="ltr">POWER_MODEL</code> | اسم النموذج |
| <code dir="ltr">POWER_VISION_MODEL</code> | اختياري: نموذج آخر لقراءة الشاشة |
| <code dir="ltr">POWER_LANGUAGE</code> | اختياري: <code dir="ltr">id</code> للإندونيسية أو <code dir="ltr">zh</code> للصينية، إلى جانب الإنجليزية |
| <code dir="ltr">POWER_SERVER</code> | اختياري: الأمر الذي يشغّل خادم نموذج على هذا الحاسوب |
| <code dir="ltr">POWER_FOLLOW_UP</code> | اختياري: عدد الثواني بعد الرد التي لا تلزم خلالها عبارة التنبيه؛ القيمة الافتراضية 30، و<code dir="ltr">0</code> لجعلها لازمة دائمًا |
| <code dir="ltr">POWER_VOICE</code> | اختياري: صوت آخر من Pocket TTS، مثل <code dir="ltr">george</code> أو <code dir="ltr">paul</code> أو <code dir="ltr">charles</code>؛ وإلا فالصوت <code dir="ltr">alba</code> |
| <code dir="ltr">POWER_MIC</code> | اختياري: جزء من اسم الميكروفون، مثل <code dir="ltr">AudioRelay</code>؛ وإلا فميكروفون Windows الافتراضي |
| <code dir="ltr">POWER_CITY</code> | اختياري: مدينتك لمعرفة الطقس؛ وإلا فالمدينة التي أخبرت Power أنك تسكنها |
| <code dir="ltr">POWER_SEARCH_KEY</code> | اختياري: مفتاح [Tavily](https://tavily.com)، للحصول على إجابات من الويب دون فتح المتصفح |
| <code dir="ltr">POWER_LOG_IGNORED</code> | اختياري: القيمة <code dir="ltr">1</code> تكتب أيضًا الكلام غير الموجّه إلى Power في <code dir="ltr">power.log</code>، لمعرفة سبب تجاهله |
| <code dir="ltr">POWER_TALK_KEY</code> | اختياري: مفتاح تضغط عليه مطوّلًا أثناء الكلام، مثل <code dir="ltr">ctrl+space</code> أو <code dir="ltr">f9</code>؛ ولا يحتاج ما تقوله حينها إلى عبارة التنبيه |

### تشغيل النموذج اللغوي محليًا

اضبط <code dir="ltr">POWER_SERVER</code> على أمر <code dir="ltr">llama-server</code> كما هو موضّح في <code dir="ltr">.env.example</code>، ووجّه <code dir="ltr">POWER_API_BASE</code> إلى منفذه. يشغّل Power الخادم، ويوقفه أثناء السكون لتحرير الذاكرة، ويوقفه عند الخروج. تتطلب قراءة الشاشة ملف <code dir="ltr">--mmproj</code> الخاص بالنموذج. اختُبر هذا الإعداد باستخدام Qwen3.5 4B (Q4_K_M) على معالج رسوميات بذاكرة <span dir="ltr">6 GB</span>.

## الاستخدام

تفترض الأوامر التالية أن <code dir="ltr">target\release</code> مضاف إلى <code dir="ltr">PATH</code>. وإلا فاستبدل <code dir="ltr">power</code> بـ <code dir="ltr">cargo run --release --</code>.

| الأمر | الوصف |
|---|---|
| <code dir="ltr">power run</code> | الاستماع عبر الميكروفون |
| <code dir="ltr">power run --asleep</code> | البدء مخفيًا وانتظار عبارة التنبيه |
| <code dir="ltr">power stop</code> | إيقاف المساعد قيد التشغيل |
| <code dir="ltr">power setup</code> | تنزيل ما ينقص للتعامل مع الكلام |
| <code dir="ltr">power status</code> | عرض ما هو مثبّت أو قيد التشغيل أو مفقود |
| <code dir="ltr">power settings</code> | فتح صفحة الإعدادات |
| <code dir="ltr">power phone pair</code> / <code dir="ltr">off</code> | عرض رمز إقران الهاتف أو إلغاؤه |
| <code dir="ltr">power autostart on</code> / <code dir="ltr">off</code> | تفعيل التشغيل عند تسجيل الدخول أو إيقافه. ومن دون أي من الكلمتين يعرض الحالة الحالية |
| <code dir="ltr">power chat</code> | كتابة الطلبات |
| <code dir="ltr">power ask &lt;request&gt;</code> | إرسال طلب واحد |
| <code dir="ltr">power hear &lt;file.wav&gt;</code> | معاملة تسجيل صوتي كأنه الميكروفون (‏PCM بعمق 16 بت) |
| <code dir="ltr">power say &lt;text&gt;</code> | نطق جملة للتحقق من الصوت |

قل "hey Power" أو "hello Power" أو "Peter" ثم اذكر طلبك. ولمدة 30 ثانية بعد الرد يمكنك المتابعة دون عبارة التنبيه. لمقاطعة الرد، قل "stop" أو "hey Power". وتخفي عبارة "Go to sleep" ‏Power إلى أن تناديه من جديد.

من صفحة الإعدادات يمكنك تغيير الحجم والألوان والترجمة النصية ولغة التسميات، وما إذا كان Power يعمل عند تسجيل الدخول.

## تطبيق الهاتف

يحوّل تطبيق Android الموجود في <code dir="ltr">phone/</code> (‏Android 10 أو أحدث) هاتفك إلى ميكروفون لـ Power، وإلى مكبّر صوت له إن أردت. ويبقى كل شيء يعمل على الحاسوب.

1. ثبّت ملف APK من أحدث [إصدار](https://github.com/Ridzz05/POWER/releases).
2. على الحاسوب، اسمح لـ Power في جدار حماية Windows وقل "show the QR code".
3. امسح الرمز في التطبيق، ثم تحدّث إلى Power كما لو كنت أمام الحاسوب.

يستطيع كل من يملك الرمز التحدث إلى حاسوبك، فلا تشاركه.

## طريقة العمل

```mermaid
flowchart TD
    mic["الميكروفون أو تطبيق الهاتف"] -->|"كلام"| whisper["whisper.cpp: تحويل الكلام إلى نص"]
    whisper -->|"عبارة التنبيه أو مفتاح مضغوط أو متابعة"| rules["قواعد الأوامر البسيطة"]
    rules -->|"أمر معروف"| tools["الأدوات"]
    rules -->|"إجابة دقيقة، مثل عملية حسابية"| voice["الصوت والنص والهولوغرام"]
    rules -->|"ما عدا ذلك"| model["النموذج اللغوي، على هذا الحاسوب أو لدى مزوّد"]
    model -->|"استدعاء أداة"| tools
    tools -->|"النتيجة"| model
    tools -->|"فورًا، أو بعد موافقتك عند وجود مخاطرة"| windows["Windows: التطبيقات والملفات والشاشة والفأرة ولوحة المفاتيح"]
    model -->|"الرد"| voice
```

1. **الاستماع.** يقسّم Power الصوت إلى عبارات، ويعدّ العبارة منتهية بعد 0.6 ثانية من الصمت.
2. **التعرّف.** يحوّل whisper.cpp العبارة إلى نص ويتعرّف على لغتها. ومن دون عبارة التنبيه، وخارج مدة 30 ثانية التي تلي الرد، يتجاهل Power ما سمعه.
3. **اتخاذ القرار.** تنفّذ قواعد مدمجة في البرنامج الأوامر البسيطة فورًا. ويُحال ما عداها إلى النموذج اللغوي، الذي قد يستدعي عدة أدوات على التوالي قبل أن يجيب.
4. **التنفيذ.** تعمل الأدوات من خلال Windows نفسه. وقبل أي إجراء ينطوي على مخاطرة، يسأل Power وينتظر أن تقول "yes".
5. **الرد.** يُنطق الرد أثناء توليده، ويعرضه الهولوغرام نصًا على الشاشة.

يتضمن ملف README الإنجليزي [مكوّنات Windows المستخدمة والمنافذ المحلية](../../README.md#how-it-works).

## الأمان والخصوصية

تُفتح التطبيقات المثبّتة والمجلدات وصفحات الويب دون تأكيد. ويطلب Power أن تقول "yes" قبل:

- تنفيذ أمر؛
- فتح اختصار على سطح المكتب أو نافذة طرفية أو ملف قابل للتنفيذ؛
- الكتابة في نافذة طرفية؛
- الضغط على Enter أو اللصق في نافذة طرفية، أو في نافذة Claude أو Tern؛
- الضغط على Enter في أي مكان آخر عدا شريط العنوان أو مربع البحث، ما لم تطلب ذلك بنفسك، لأنه قد يرسل رسالة؛
- النقر على ما يؤدي إلى إرسال أو حذف أو إنفاق؛
- إفراغ إحدى قوائمك.

يتخطى وضع bypass، الذي تفعّله وتوقفه بصوتك، هذه الأسئلة. ويكون متوقفًا عند كل بدء تشغيل.

تُرسل لقطات الشاشة ومحتوى الذاكرة إلى النموذج اللغوي الذي تحدده. وإذا كان النموذج لدى مزوّد خارجي، فإنها تغادر حاسوبك. وتُرسل أسماء الأغاني إلى YouTube، والمدينة إلى Open-Meteo، والأسئلة الموجّهة إلى الويب إلى Google، أو إلى Tavily عند ضبط مفتاح. وتُرسل العملات المراد تحويلها إلى Frankfurter، وتُقرأ عناوين الأخبار من Antara أو BBC News. ويجري التعرّف على الكلام على هذا الحاسوب، إلا إذا ضبطت <code dir="ltr">POWER_STT=groq</code>، فعندئذٍ يُرسل ما يلتقطه الميكروفون إلى Groq.

| الملف | المحتوى |
|---|---|
| <code dir="ltr">memory.md</code> | معلومات دائمة عنك، واحدة في كل سطر، بحد أقصى 2500 حرف. يمكنك تعديل الأسطر أو حذفها بحرية. النسخة السابقة هي <code dir="ltr">memory.md.bak</code>. |
| <code dir="ltr">conversations/&lt;date&gt;.md</code> | ما قيل وما نُفّذ في كل يوم |
| <code dir="ltr">lists.md</code> | قوائمك وملاحظاتك؛ عدّلها بحرية |
| <code dir="ltr">reminders.json</code> | التذكيرات والمؤقتات القادمة |
| <code dir="ltr">power.log</code> | ما قيل وما نُفّذ، مع المدد الزمنية والأخطاء. عند تجاوز <span dir="ltr">1 MB</span> يُحتفظ بالنصف الأحدث فقط |

هذه الملفات نصوص عادية في مجلد المشروع، وهي مستثناة من Git، وكذلك <code dir="ltr">.env</code>. ولا يُكتب فيها الكلام غير الموجّه إلى Power. والاستثناء هو <code dir="ltr">POWER_LOG_IGNORED</code> إذا ضبطته.

## استكشاف الأخطاء وإصلاحها

| المشكلة | ما يمكن تجربته |
|---|---|
| لا يبدأ Power، أو ثمة شيء مفقود | نفّذ <code dir="ltr">power status</code>: السطر المعلَّم بـ <code dir="ltr">!</code> يوضّح ما يجب إصلاحه |
| يسيء Power سماع الأوامر القصيرة | استخدم نموذج Whisper الأكبر من قسم [التثبيت](#التثبيت)، وتحقق من <code dir="ltr">POWER_MIC</code> |
| تنفد ذاكرة معالج الرسوميات، أو تصبح الردود بطيئة | احذف <code dir="ltr">ggml-large-v3-q5_0.bin</code> كي يستخدم Power النموذج الأصغر |
| لا يفتح Power شيئًا، أو يفتح الشيء الخطأ | راجع في <code dir="ltr">power.log</code> ما سمعه وما فعله |
| لا يتصل الهاتف | اسمح لـ Power في جدار حماية Windows، وللشبكات العامة أيضًا إذا كانت شبكتك منها، وتأكد من أن الجهازين على الشبكة نفسها |
| يتصرف Power بعد إعادة بنائه كما في السابق | نفّذ <code dir="ltr">power stop</code> ثم <code dir="ltr">power autostart on</code> لتحديث النسخة المثبّتة |

إذا لم ينفع ذلك، فافتح [بلاغًا](https://github.com/Ridzz05/POWER/issues) يتضمن الخطوات والأسطر ذات الصلة من <code dir="ltr">power.log</code>. احذف البيانات الشخصية أولًا.

## التطوير والمساهمة

راجع [Development](../../README.md#development) و[Contributing](../../README.md#contributing) في ملف README الإنجليزي. نرحّب بتصحيحات هذه الترجمة.

## الفريق

M. Rizki Algipari, Muhammad Ilham Fajri, Yonathan Rinfi

## الترخيص

‏[Apache License 2.0 مع Commons Clause](../../LICENSE): يمكنك استخدام البرنامج ودراسته وتعديله ومشاركته، في المنزل أو في العمل، لكن لا يجوز بيعه، ولا بيع خدمة تستمد قيمتها منه في المقام الأول. أرفق [NOTICE](../../NOTICE) والترخيص بكل نسخة، أيًّا كان اسمها. الشيفرة المصدرية متاحة (source-available)، لكن البرنامج ليس مفتوح المصدر وفق تعريف OSI.

هذا الملخص للعلم فقط؛ والنص الإنجليزي في <code dir="ltr">LICENSE</code> هو الملزم. ولكلٍّ من whisper.cpp وllama.cpp وsherpa-onnx والنماذج والأصوات ومكتبات Rust تراخيصها الخاصة.

</div>
