### Clipboard Manager: every text of the window, in Arabic.
### The keys are the same as in locales/en/main.ftl; see docs/TRANSLATING.md.

## Times and dates

time-clock-am = { $time } ص
time-clock-pm = { $time } م
time-just-now = الآن
time-minutes-ago =
    { $count ->
        [one] منذ دقيقة
        [two] منذ دقيقتين
        [few] منذ { $count } دقائق
        [many] منذ { $count } دقيقة
       *[other] منذ { $count } دقيقة
    }
time-hours-ago =
    { $count ->
        [one] منذ ساعة
        [two] منذ ساعتين
        [few] منذ { $count } ساعات
        [many] منذ { $count } ساعة
       *[other] منذ { $count } ساعة
    }
time-today-at = اليوم { $time }
time-yesterday-at = أمس { $time }
time-date-at = { $date } { $time }
date-day-month = { $day } { $month }
date-day-month-year = { $day } { $month } { $year }
date-weekday-date = { $weekday } { $date }
weekday-mon = الإثنين
weekday-tue = الثلاثاء
weekday-wed = الأربعاء
weekday-thu = الخميس
weekday-fri = الجمعة
weekday-sat = السبت
weekday-sun = الأحد
month-jan = يناير
month-feb = فبراير
month-mar = مارس
month-apr = أبريل
month-may = مايو
month-jun = يونيو
month-jul = يوليو
month-aug = أغسطس
month-sep = سبتمبر
month-oct = أكتوبر
month-nov = نوفمبر
month-dec = ديسمبر

## Day headers in the list

group-pinned = المثبتة
group-today = اليوم
group-yesterday = أمس
group-this-week = هذا الأسبوع
group-this-month = هذا الشهر
group-older = أقدم

## Names: sort orders, views, filters, item kinds, search modes

sort-best-match = الأقرب تطابقًا
sort-recent = الأحدث
sort-oldest = الأقدم
sort-a-to-z = أبجديًا
sort-most-used = الأكثر استخدامًا
view-grid = شبكة
view-list = قائمة
view-detail = تفاصيل
filter-all = الكل
filter-text = النصوص
filter-links = الروابط
filter-images = الصور
filter-files = الملفات
filter-pinned = المثبتة
filter-programs = البرامج
filter-programs-all = كل البرامج
filter-programs-count =
    { $count ->
        [one] برنامج واحد
        [two] برنامجان
        [few] { $count } برامج
        [many] { $count } برنامجًا
       *[other] { $count } برنامج
    }
filter-programs-tip = اعرض النسخ من البرامج التي تختارها فقط
filter-programs-search = ابحث في البرامج
filter-programs-none-match = لا توجد برامج مطابقة
filter-program-none = بدون برنامج
kind-text = نص
kind-link = رابط
kind-image = صورة
kind-files = ملفات
item-image = صورة
search-mode-smart = ذكي
search-mode-meaning = بالمعنى
search-mode-words = الكلمات نفسها
search-mode-smart-help = الكلمات نفسها والمعاني القريبة معًا (موصى به)
search-mode-meaning-help = بالمعنى فقط: «رحلة» تجد «طيران إلى جدة»
search-mode-words-help = العناصر التي تحتوي ما تكتبه فقط
top-sort-by = ترتيب حسب
top-sort-by-heading = ترتيب حسب
top-results =
    { $count ->
        [one] نتيجة واحدة
        [two] نتيجتان
        [few] { $count } نتائج
        [many] { $count } نتيجة
       *[other] { $count } نتيجة
    }
list-show-weaker =
    { $count ->
        [one] إظهار نتيجة أضعف واحدة
        [two] إظهار نتيجتين أضعف
        [few] إظهار { $count } نتائج أضعف
        [many] إظهار { $count } نتيجة أضعف
       *[other] إظهار { $count } نتيجة أضعف
    }
list-hide-weaker =
    { $count ->
        [one] إخفاء نتيجة أضعف واحدة
        [two] إخفاء نتيجتين أضعف
        [few] إخفاء { $count } نتائج أضعف
        [many] إخفاء { $count } نتيجة أضعف
       *[other] إخفاء { $count } نتيجة أضعف
    }
list-empty-title = سيظهر سجل الحافظة هنا
list-empty-help =
    انسخ أي شيء، أو أفلت الملفات هنا.
    اضغط { $key } في أي مكان لتختار نسخة وتلصقها.
list-empty-help-no-key =
    انسخ أي شيء، أو أفلت الملفات هنا.
    افتح هذه النافذة فوق برنامج آخر لتختار نسخة وتلصقها.
list-no-matches = لا نتائج لـ «{ $query }»
list-clear-search = مسح البحث
list-set-up-meaning = فعّل البحث بالمعنى
popup-open-window = فتح النافذة الكاملة
popup-close = إغلاق
popup-key-paste = لصق
popup-key-copy = نسخ
popup-key-plain = كنص
popup-key-clear = مسح البحث
popup-key-save = حفظ
popup-key-cancel = إلغاء
popup-key-quick = لصق سريع
popup-key-all = كل الاختصارات
quick-paste-keys = Ctrl+1 حتى 9
list-try-smart = جرّب البحث «الذكي» بدلًا منه
list-try-other-words = جرّب كلمات أقل أو مختلفة.
list-search-all-not-text = ابحث في كل العناصر، لا في النصوص فقط
list-search-all-not-links = ابحث في كل العناصر، لا في الروابط فقط
list-search-all-not-images = ابحث في كل العناصر، لا في الصور فقط
list-search-all-not-files = ابحث في كل العناصر، لا في الملفات فقط
list-search-all-not-pinned = ابحث في كل العناصر، لا في المثبتة فقط
list-search-all-tags = ابحث في كل العناصر، لا في #{ $tag } فقط
list-show-all-programs = اعرض النسخ من كل البرامج
list-none-yet = لا شيء هنا بعد
list-none-yet-text = لا يوجد نص بعد
list-none-yet-links = لا توجد روابط بعد
list-none-yet-images = لا توجد صور بعد
list-none-yet-files = لا توجد ملفات بعد
list-none-yet-pinned = لا توجد عناصر مثبتة بعد

## Main window

top-settings = الإعدادات
top-add = إضافة
top-add-files-tip = اكتب نصًا جديدًا، أو أضف ملفات أو مجلدًا للبحث فيه (يمكنك أيضًا إفلاتها على النافذة)
top-new-text = نص جديد…
top-add-files = إضافة ملفات…
top-add-folder = إضافة مجلد…
top-details-pane = لوحة التفاصيل
search-hint-images = ابحث في النصوص والصور بالمعنى…
search-hint-meaning = ابحث بالكلمات أو بالمعنى…
search-hint = ابحث في الحافظة…
search-hint-short = ابحث…
search-clear = مسح (Esc)
tags-show-all = إظهار كل الوسوم
tags-filter-tip = العناصر ذات هذا الوسم فقط · انقر بالزر الأيمن للمزيد
tags-remove-everywhere = إزالة #{ $tag } من كل العناصر ({ $count })
tags-more =
    { $count ->
        [one] +وسم واحد
        [two] +وسمان
        [few] +{ $count } وسوم
        [many] +{ $count } وسمًا
       *[other] +{ $count } وسم
    }
tags-search = ابحث في الوسوم
tags-none-match = لا توجد وسوم مطابقة
tags-chip = # { $tag }
tags-add-one = + { $tag }
tags-with-count = { $tag }   { $count }
update-version-label = { $version } (بناء { $build })
update-available = الإصدار { $version } متاح
update-verifying = جارٍ التحقق من تنزيل الإصدار { $version }…
update-downloading = جارٍ تنزيل الإصدار { $version }…
update-failed = تعذّر التحديث: { $error }
update-failed-title = تعذّر التحديث
update-progress = { $done } / { $total } ميغابايت
download-retrying =
    { $seconds ->
        [one] انقطع الاتصال. إعادة المحاولة بعد ثانية واحدة…
        [two] انقطع الاتصال. إعادة المحاولة بعد ثانيتين…
        [few] انقطع الاتصال. إعادة المحاولة بعد { $seconds } ثوانٍ…
        [many] انقطع الاتصال. إعادة المحاولة بعد { $seconds } ثانية…
       *[other] انقطع الاتصال. إعادة المحاولة بعد { $seconds } ثانية…
    }
update-skip = تخطَّ هذا الإصدار
update-download = تنزيل
update-restart = أعد التشغيل للتحديث
update-try-again = حاول مجددًا
update-whats-new = ما الجديد
common-cancel = إلغاء
status-model-loading = جارٍ تحميل نموذج البحث…
status-model-unavailable = نموذج البحث غير متاح · أصلحه من الإعدادات
status-model-failing = خادم البحث لا يعمل · حاول مجددًا
status-model-failing-tip = البحث بالمعنى يفشل الآن. يحاول التطبيق مجددًا من تلقاء نفسه، وانقر لتحاول الآن.
status-model-words-only = بالكلمات فقط
status-model-tip = نموذج البحث: انقر للتغيير
status-model-on = البحث بالمعنى يعمل
status-model-none = بالكلمات فقط · أضف نموذجًا للبحث
status-model-tip-named = نموذج البحث: { $model } على { $server }. انقر للتغيير.
status-indexing = جارٍ الفهرسة · { $done } من { $total }
status-adding-files = جارٍ إضافة الملفات · أُضيف { $count }
status-backup-saving = جارٍ حفظ النسخة الاحتياطية · { $done } من { $total }
status-backup-checking = جارٍ فحص النسخة الاحتياطية…
status-backup-restoring = جارٍ استعادة النسخة الاحتياطية · { $done } من { $total }
status-pause-recording = إيقاف التسجيل مؤقتًا
status-resume-recording = استئناف التسجيل
status-pause = إيقاف مؤقت
status-resume = استئناف
status-recording-stopped = توقف التسجيل بسبب خطأ · ابدأه من جديد
status-recording-stopped-tip = توقف التسجيل بعد أخطاء متكررة. انقر لتبدأه من جديد.
status-shortcut-taken = الاختصار { $keys } يستخدمه تطبيق آخر
status-open-shortcut-settings = افتح إعدادات الاختصارات
status-dismiss-error = انقر للإغلاق
status-key-paste = لصق
status-key-copy = نسخ
status-key-all = كل الاختصارات
list-drop-files = أفلت لإضافتها إلى مكتبتك القابلة للبحث
item-files-count =
    { $count ->
        [one] ملف واحد
        [two] ملفان
        [few] { $count } ملفات
        [many] { $count } ملفًا
       *[other] { $count } ملف
    }
item-empty = (فارغ)
item-color = لون · { $value }
item-by-meaning = بالمعنى
item-by-meaning-tip = معناه مشابه لما تبحث عنه
# Over the number on each of several selected items.
item-turn-tip = تُلصق العناصر بترتيب الأرقام. لجعل عنصر هو الأخير، انقره مرتين مع الضغط على Ctrl.
item-delete = حذف
item-pin = تثبيت
item-unpin = إلغاء التثبيت
item-copy = نسخ
item-give-name = إضافة اسم
item-rename = تغيير الاسم
order-window-title = Clipboard Manager: اللصق بالترتيب
order-title = لصق بالترتيب
order-count = { $place } من { $total }
order-close = إيقاف اللصق بالترتيب
order-next = يلصق العنصر التالي
order-click = انقر عنصرًا للصقه
order-key-taken = برنامج آخر يستخدم { $keys }. انقر عنصرًا
order-done = تم لصق الكل
order-pasted = { $name }، تم لصقه
order-only-copied = { $name }، تم نسخه ولم يُلصق
new-text-title = نص جديد
new-text-close = إغلاق
new-text-text = النص
new-text-pinned = مثبّت، فيبقى دائمًا
item-name = الاسم
item-name-hint = اسم تجده به
item-name-keys = اضغط Enter للحفظ أو Esc للإلغاء. ترك الحقل فارغًا يحذف الاسم.
item-open-details = فتح التفاصيل
item-paste-into = لصق في { $app }
item-paste = لصق
item-paste-unavailable = افتح هذه النافذة باختصارك من برنامج آخر لتلصق فيه
item-paste-plain = لصق كنص عادي
item-copy-only = نسخ فقط
item-copy-plain = نسخ كنص عادي
item-copy-image-text = نسخ النص الذي فيها
item-paste-image-text = لصق النص الذي فيها
item-view-full-screen = عرض بملء الشاشة
item-open-in-photos = فتح في تطبيق الصور
item-ignore-app = عدم التسجيل أبدًا من هذا البرنامج…
item-menu = الإجراءات
item-paste-group =
    { $count ->
        [one] لصق عنصر واحد
        [two] لصق العنصرين معًا
        [few] لصق { $count } عناصر معًا
        [many] لصق { $count } عنصرًا معًا
       *[other] لصق { $count } عنصر معًا
    }
item-paste-order =
    { $count ->
        [one] لصق عنصر واحد بالترتيب
        [two] لصق عنصرين بالترتيب
        [few] لصق { $count } عناصر بالترتيب
        [many] لصق { $count } عنصرًا بالترتيب
       *[other] لصق { $count } عنصر بالترتيب
    }
item-copy-group =
    { $count ->
        [one] نسخ عنصر واحد
        [two] نسخ العنصرين معًا
        [few] نسخ { $count } عناصر معًا
        [many] نسخ { $count } عنصرًا معًا
       *[other] نسخ { $count } عنصر معًا
    }
item-pin-group =
    { $count ->
        [one] تثبيت عنصر واحد
        [two] تثبيت العنصرين
        [few] تثبيت { $count } عناصر
        [many] تثبيت { $count } عنصرًا
       *[other] تثبيت { $count } عنصر
    }
item-unpin-group =
    { $count ->
        [one] إلغاء تثبيت عنصر واحد
        [two] إلغاء تثبيت العنصرين
        [few] إلغاء تثبيت { $count } عناصر
        [many] إلغاء تثبيت { $count } عنصرًا
       *[other] إلغاء تثبيت { $count } عنصر
    }
item-tag-group =
    { $count ->
        [one] إضافة وسم إلى عنصر واحد
        [two] إضافة وسم إلى العنصرين
        [few] إضافة وسم إلى { $count } عناصر
        [many] إضافة وسم إلى { $count } عنصرًا
       *[other] إضافة وسم إلى { $count } عنصر
    }
item-delete-group =
    { $count ->
        [one] حذف عنصر واحد
        [two] حذف العنصرين
        [few] حذف { $count } عناصر
        [many] حذف { $count } عنصرًا
       *[other] حذف { $count } عنصر
    }
group-selected =
    { $count ->
        [one] عنصر واحد محدد
        [two] عنصران محددان
        [few] { $count } عناصر محددة
        [many] { $count } عنصرًا محددًا
       *[other] { $count } عنصر محدد
    }
group-pin = تثبيت
group-unpin = إلغاء التثبيت
group-paste = لصق معًا
group-tag = إضافة وسم
group-order = لصق بالترتيب
group-copy = نسخ معًا
group-paste-tip = لصق معًا بترتيب الأرقام
group-copy-tip = نسخ معًا بترتيب الأرقام
group-delete = حذف
group-clear = إلغاء التحديد
keys-sheet-title = اختصارات لوحة المفاتيح
keys-sheet-close = إغلاق
keys-sheet-search = ابحث في الاختصارات
keys-sheet-nothing = لا يوجد اختصار بهذه الكلمات
keys-sheet-change = تغيير
keys-sheet-change-tip = تغيير الاختصارات من الإعدادات
keys-group-everywhere = في أي مكان في ويندوز
keys-group-paste = اللصق والنسخ
keys-group-item = العنصر المحدد
keys-group-move = التنقل والتحديد
keys-group-window = هذه النافذة
# What each key does, in a few words: the group's title says the rest.
keys-open-popup = فتح النافذة السريعة
keys-open-window = فتح النافذة الكاملة
keys-skip-next = لا تسجّل النسخة التالية
keys-paste-next = لصق التالي بالترتيب
keys-paste = لصق
keys-paste-plain = لصق نصًا عاديًا
keys-copy-only = نسخ فقط
keys-quick-paste = لصق أحد التسعة الأولى
keys-pin = تثبيت أو إلغاء التثبيت
keys-name = تسمية العنصر
keys-tag = إضافة وسم
keys-details = فتح التفاصيل
keys-menu = فتح قائمته
keys-delete = حذف
keys-delete-alone = حذف، والبحث فارغ
keys-undo-delete = التراجع عن الحذف
keys-full-screen = الصورة بملء الشاشة
keys-move = لأعلى أو لأسفل
keys-move-grid = بين البطاقات
keys-kinds = عرض نوع واحد
keys-select-one = تحديد عنصر آخر
keys-select-up-to = التحديد حتى هناك
keys-select-next = تحديد التالي أيضًا
keys-select-all = تحديد الكل
keys-new-text = كتابة نص جديد
keys-view = تبديل طريقة العرض
keys-close-messages = إغلاق كل الرسائل
keys-back = رجوع، أو إخفاء
keys-this-sheet = عرض الاختصارات
viewer-previous = الصورة السابقة
viewer-next = الصورة التالية
viewer-close = إغلاق ملء الشاشة
viewer-image-missing = ملف الصورة مفقود.
viewer-count = { $at } من { $count }
checklist-title = ابدأ من هنا
checklist-copy = انسخ أي شيء في أي برنامج
checklist-paste = اضغط { $keys } في برنامج آخر، ثم الصق عنصرًا
checklist-paste-no-key = افتح هذه النافذة فوق برنامج آخر، ثم الصق عنصرًا
checklist-pin = ثبّت عنصرًا ليبقى في الأعلى
checklist-start-at-sign-in = شغّله تلقائيًا عند تسجيل الدخول إلى ويندوز
checklist-win-v = اجعل Win+V يفتح هذا التطبيق بدلًا من محفوظات ويندوز
checklist-meaning = فعّل البحث بالمعنى (اختياري)
checklist-set-up = إعداد
checklist-meaning-found = فعّل البحث بالمعنى مع { $server } على هذا الجهاز
checklist-turn-on = تفعيل
checklist-close = إغلاق قائمة البدء
whats-new-title = ما الجديد في الإصدار { $version }
whats-new-close = إغلاق
licenses-title = لغات تلوين الكود
licenses-close = إغلاق
hint-with-keys = { $action } ({ $keys })
details-only-this-tag = إظهار العناصر ذات هذا الوسم فقط
details-remove-tag = إزالة الوسم
details-tag-hint = وسم، وآخر…
details-add-tag = إضافة وسم
details-tag = وسم
details-add-tag-tip = إضافة وسم
details-add-name = إضافة اسم
details-add-name-tip = سمِّه لتجده بسهولة
details-close = إغلاق التفاصيل (Esc)
details-pinned = مثبَّت
details-from-files = من ملفاتك
details-formatted = مع التنسيق
details-copied-from = من { $app }
details-delete = حذف
details-unpin = إلغاء التثبيت
details-pin-keep = تثبيت: احتفظ به دائمًا
details-save-image = حفظ الصورة باسم…
details-view-full-screen = عرض بملء الشاشة
details-open-in-photos = فتح في تطبيق الصور
details-show-in-folder = إظهار في المجلد
details-open-in-browser = فتح في المتصفح
details-more-ways = طرق أخرى للصق أو النسخ
item-shape-upper = أحرف كبيرة
item-shape-lower = أحرف صغيرة
item-shape-one-line = في سطر واحد
item-shape-json = ترتيب JSON
item-shape-lines =
    { $count ->
        [one] سطر واحد
        [two] سطران
        [few] { $count } أسطر
        [many] { $count } سطرًا
       *[other] { $count } سطر
    }
item-shape-count =
    { $count ->
        [one] نتيجة واحدة
        [two] نتيجتان
        [few] { $count } نتائج
        [many] { $count } نتيجة
       *[other] { $count } نتيجة
    }
group-format-convert = تنسيق وتحويل
group-cleanup = تنظيف
group-arabic = عربي
group-lines-case = الأسطر وحالة الأحرف
group-smart = كشف ذكي
group-developer = أدوات المطورين
group-link-clean = تنظيف وفتح
group-link-copy-as = صيغ أخرى
group-image-copy = صيغ أخرى
group-image-export = تحسين وقراءة
group-file-paths = المسارات
group-file-actions = فتح وقراءة
combine-toggle = دمج
combine-toggle-hint = علّم على أكثر من إجراء لتحصل على نتيجة واحدة. الضغط على إجراء مع Shift يفعل الشيء نفسه.
combine-copy-result = نسخ النتيجة ({ $count })
combine-paste-result = لصق النتيجة ({ $count })
combine-empty-result = هذه التحويلات تترك النص فارغًا
combine-save-preset = حفظ كوصفة
combine-reset = مسح
menu-filter-hint = ابحث في الإجراءات…
menu-filter-empty = لا توجد إجراءات مطابقة
# Other words the menu's search finds an action by. They are never shown.
menu-words-join-comma = دمج بفاصلة
menu-words-escape-json = هروب كنص JSON
menu-words-unescape-json = فك هروب النص
menu-words-url-no-query = نسخ بدون الاستعلام
menu-no-result = هذا الإجراء يُنفَّذ مباشرة وليس له معاينة.
group-presets = وصفات محفوظة
preset-steps =
    { $count ->
        [one] خطوة واحدة
        [two] خطوتان
        [few] { $count } خطوات
        [many] { $count } خطوة
       *[other] { $count } خطوة
    }
preset-delete = حذف الوصفة
preset-name-hint = اسم الوصفة…
item-append-newest = إضافة إلى أحدث عنصر
item-paste-keystrokes = كتابة النص كضغطات مفاتيح
item-show-qr = إظهار رمز QR
qr-modal-title = امسح رمز QR
editor-find-replace = بحث واستبدال
editor-find-hint = بحث عن…
editor-replace-hint = استبدال بـ…
editor-regex = تعبير نمطي
editor-replace-all = استبدال الكل
item-shape-numbered-list = قائمة مرقّمة (1. 2. 3.)
item-shape-join-comma = ضم الأسطر بفاصلة
item-shape-quote-lines = تنصيص كل سطر
item-shape-reverse-lines = عكس ترتيب الأسطر
item-shape-count-dupes = عدّ الأسطر المكررة
# Names with $does: "paste" while a click on the action pastes into another
# program, "copy" while it only copies.
item-shape-sha256 =
    { $does ->
        [paste] لصق بصمة SHA-256
       *[copy] نسخ بصمة SHA-256
    }
item-shape-inspect-uuid = تحليل UUID / ULID
item-shape-explain-cron = شرح جدول Cron
item-shape-curl-json = تحويل cURL إلى JSON
item-shape-table-md = تحويل إلى جدول Markdown
item-shape-table-json = تحويل الجدول إلى JSON
item-shape-mask-secrets = إخفاء الأسرار والإيميلات
item-shape-url-path =
    { $does ->
        [paste] لصق المسار فقط
       *[copy] نسخ المسار فقط
    }
item-shape-url-curl =
    { $does ->
        [paste] لصق كأمر cURL
       *[copy] نسخ كأمر cURL
    }
item-shape-url-defang = تعطيل الرابط للمشاركة الآمنة
item-shape-url-refang = استعادة الرابط المعطّل
item-image-copy-markdown =
    { $does ->
        [paste] لصق كصورة Markdown
       *[copy] نسخ كصورة Markdown
    }
item-image-copy-webp = نسخ بصيغة WebP
item-image-trim-borders = قص الهوامش الفارغة
item-image-strip-exif = إزالة بيانات EXIF
item-file-copy-wsl =
    { $does ->
        [paste] لصق مسار WSL
       *[copy] نسخ مسار WSL
    }
item-file-open-editor = فتح في { $editor }
item-file-copy-hash =
    { $does ->
        [paste] لصق بصمة SHA-256
       *[copy] نسخ بصمة SHA-256
    }
item-file-copy-meta =
    { $does ->
        [paste] لصق معلومات الملف
       *[copy] نسخ معلومات الملف
    }
item-meta-folder = مجلد
item-shape-minify-json = ضغط JSON في سطر
item-shape-json-yaml =
    { $does ->
        [paste] لصق بصيغة YAML
       *[copy] نسخ بصيغة YAML
    }
item-shape-code-block =
    { $does ->
        [paste] لصق كـ Markdown code block
       *[copy] نسخ كـ Markdown code block
    }
item-shape-code-block-short =
    { $does ->
        [paste] لصق ككتلة كود
       *[copy] نسخ ككتلة كود
    }
item-shape-escape-json = تحويل إلى نص JSON
item-shape-unescape-json = إرجاع نص JSON إلى أصله
item-shape-encode-base64 = ترميز Base64
item-shape-decode-base64 = فك Base64
item-shape-decode-jwt = فك محتوى JWT
item-shape-unix-date = تحويل طابع Unix لتاريخ
item-shape-color-hsl =
    { $does ->
        [paste] لصق بصيغة HSL
       *[copy] نسخ بصيغة HSL
    }
item-shape-extract-urls = استخراج الروابط
item-shape-extract-emails = استخراج الإيميلات
item-shape-collapse-spaces = ضغط المسافات الزائدة
item-shape-remove-empty = حذف الأسطر الفارغة
item-shape-strip-html = إزالة وسوم HTML
item-shape-normalize-arabic = توحيد الحروف العربية
item-shape-remove-tashkeel = إزالة التشكيل
item-shape-digits-latin = أرقام ١٢٣ ← 123
item-shape-digits-arabic = أرقام 123 ← ١٢٣
item-shape-dedupe-lines = حذف الأسطر المكررة
item-shape-sort-lines = ترتيب الأسطر أبجديًا
item-shape-bullet-list = قائمة نقطية (- )
item-shape-title = بداية كل كلمة كبيرة
item-shape-camel = camelCase
item-shape-snake = snake_case
item-shape-kebab = kebab-case
item-shape-clean-url = حذف معاملات التتبع
item-shape-clean-url-short = تنظيف الرابط
item-shape-url-no-query =
    { $does ->
        [paste] لصق الرابط بدون الإضافات
       *[copy] نسخ الرابط بدون الإضافات
    }
item-shape-url-decode = فك ترميز الرابط
item-open-link-private = فتح في نافذة خاصة
item-shape-url-domain =
    { $does ->
        [paste] لصق النطاق فقط
       *[copy] نسخ النطاق فقط
    }
item-shape-url-markdown =
    { $does ->
        [paste] لصق كرابط Markdown
       *[copy] نسخ كرابط Markdown
    }
item-shape-url-html =
    { $does ->
        [paste] لصق كرابط HTML
       *[copy] نسخ كرابط HTML
    }
item-shape-url-query-json = معاملات الرابط كـ JSON
item-image-copy-file = نسخ كملف
item-image-copy-base64 =
    { $does ->
        [paste] لصق كـ Base64 Data URL
       *[copy] نسخ كـ Base64 Data URL
    }
item-image-copy-base64-short =
    { $does ->
        [paste] لصق Base64
       *[copy] نسخ Base64
    }
item-image-copy-jpeg = نسخ JPEG مضغوط
item-image-copy-resized =
    { $does ->
        [paste] لصق بنصف الحجم (حتى 1280px)
       *[copy] نسخ بنصف الحجم (حتى 1280px)
    }
item-image-rotate-90 =
    { $does ->
        [paste] لصق مدوّر 90°
       *[copy] نسخ مدوّر 90°
    }
item-image-read-again = إعادة قراءة النص
item-file-copy-path =
    { $does ->
        [paste] لصق المسار
       *[copy] نسخ المسار
    }
item-file-copy-paths =
    { $does ->
        [paste] لصق المسارات
       *[copy] نسخ المسارات
    }
item-file-copy-quoted =
    { $does ->
        [paste] لصق المسار بعلامات تنصيص
       *[copy] نسخ المسار بعلامات تنصيص
    }
item-file-copy-slashes =
    { $does ->
        [paste] لصق بشرطة مائلة /
       *[copy] نسخ بشرطة مائلة /
    }
item-file-copy-names =
    { $does ->
        [paste]
            { $count ->
                [one] لصق اسم الملف
               *[other] لصق أسماء الملفات
            }
       *[copy]
            { $count ->
                [one] نسخ اسم الملف
               *[other] نسخ أسماء الملفات
            }
    }
item-file-open = فتح الملف
item-file-open-terminal = فتح في Terminal
item-file-copy-contents =
    { $does ->
        [paste] لصق محتوى الملف
       *[copy] نسخ محتوى الملف
    }
item-path-open-explorer = فتح في File Explorer
item-path-reveal-explorer = إظهار في File Explorer
details-code-lines =
    { $count ->
        [one] سطر برمجي واحد
        [two] سطران برمجيان
        [few] { $count } أسطر برمجية
        [many] { $count } سطرًا برمجيًا
       *[other] { $count } سطر برمجي
    }
details-characters =
    { $count ->
        [one] حرف واحد
        [two] حرفان
        [few] { $count } أحرف
        [many] { $count } حرفًا
       *[other] { $count } حرف
    }
details-words =
    { $count ->
        [one] كلمة واحدة
        [two] كلمتان
        [few] { $count } كلمات
        [many] { $count } كلمة
       *[other] { $count } كلمة
    }
details-image-size = { $size } بكسل
details-no-text = لا نص فيها
details-reading-text = جارٍ قراءة النص…
details-read-failed = تعذرت قراءة النص
details-read-again = حاول مجددًا
details-image-missing = ملف الصورة مفقود.
details-text-in-image = النص في الصورة
details-select-an-item = اختر عنصرًا لعرضه هنا
details-nothing-to-show = لا شيء لعرضه
details-keys-to-start =
    { $count ->
        [one] اختصار واحد يكفي للبدء
        [two] اختصاران يكفيان للبدء
        [3] ثلاثة اختصارات تكفي للبدء
        [few] { $count } اختصارات تكفي للبدء
        [many] { $count } اختصارًا يكفي للبدء
       *[other] { $count } اختصار يكفي للبدء
    }
details-key-open = فتح النافذة السريعة في أي برنامج
details-key-open-window = فتح هذه النافذة في أي برنامج
details-key-paste = لصق
details-key-all = كل الاختصارات
shortcut-needs-modifier-global = أضف Ctrl أو Alt أو Shift أو Win
shortcut-needs-modifier = أضف Ctrl أو Alt أو Shift
shortcut-press-keys = اضغط المفاتيح…
shortcut-off = معطّل · انقر للتعيين
shortcut-recording-tip = اضغط المفاتيح الجديدة · Backspace للتعطيل · Esc للإلغاء
shortcut-click-to-set = انقر ثم اضغط المفاتيح الجديدة
toast-save-anyway = احفظه على أي حال
toast-show = إظهار
toast-skip-next = لن تُحفظ النسخة التالية
toast-history-almost-full = امتلأ سجلك بنسبة 90%: { $used } من { $limit }. حين يمتلئ تُحذف الأقدم أولًا.
toast-history-change-limit = غيّر الحد
toast-undo = تراجع
toast-close = إغلاق
# The button under two or more messages.
toast-close-all = إغلاق الكل ({ $count })
toast-images-refused = خادم البحث لا يقبل الصور، فيُبحث عنها بالنص الذي فيها.
toast-images-off = أوقف إرسال الصور
toast-studio-elsewhere = يعمل Unsloth Studio على { $address }، لا على العنوان المحفوظ له.
toast-use-studio-address = استخدم هذا العنوان
toast-studio-address-used = حُفظ عنوان Unsloth Studio: { $address }
toast-images-turned-off = أُوقف إرسال الصور لهذا النموذج.

## Settings

settings-page-general = عام
settings-page-search = الذكاء الاصطناعي والبحث
settings-page-servers = الخوادم
settings-page-privacy = الخصوصية
settings-page-about = حول التطبيق
settings-page-clipboard = الحافظة
settings-page-shortcuts = الاختصارات واللصق
settings-page-appearance = المظهر
app-title = مدير الحافظة
settings-back = رجوع (Esc)
settings-title = الإعدادات
settings-saved-automatically = تُحفظ التغييرات تلقائيًا
settings-back-to-default = العودة إلى الافتراضي
settings-browse = استعراض…
settings-filter-matching = الملفات المطابقة
settings-filter-all = كل الملفات
settings-language-and-time = اللغة والوقت
settings-start-and-tray = البدء وعلبة النظام
settings-language = اللغة
settings-language-hint = القوائم والأزرار والرسائل
settings-time-format = تنسيق الوقت
settings-time-format-hint = الأوقات في القائمة والتفاصيل، مثل 14:30 أو 2:30 م
settings-time-24h = 24 ساعة
settings-time-12h = 12 ساعة
settings-start-at-sign-in = التشغيل عند تسجيل الدخول
settings-start-at-sign-in-hint = يفتح التطبيق في الخلفية كلما سجّلت الدخول إلى ويندوز
settings-tray = الاستمرار في العمل من علبة النظام
settings-tray-hint = يعرض أيقونة في علبة النظام قرب الساعة
settings-tray-help = إغلاق النافذة أو تصغيرها يخفيها هناك ويستمر حفظ ما تنسخه. انقر الأيقونة للفتح، وانقر بالزر الأيمن للخروج. ومع تفعيل «التشغيل عند تسجيل الدخول» أيضًا، يبدأ التطبيق مخفيًا في علبة النظام.
settings-startup-note = يبدأ التطبيق مخفيًا في علبة النظام.
settings-updates = التحديثات
settings-update-check = التحقق من التحديثات تلقائيًا
settings-update-check-hint = يبحث عن إصدار جديد عند بدء التطبيق ومرة يوميًا
settings-update-check-help = يُجلب ملف الإصدار من GitHub فقط، ولا يُرسل أي شيء عنك أو عن حافظتك.
settings-update-download = تنزيل التحديثات تلقائيًا
settings-update-download-hint = تُنزَّل الإصدارات الجديدة في الخلفية وتُثبَّت عند الخروج، وعند إيقافه يُطلب إذنك أولًا
settings-version = الإصدار
settings-version-hint = يُتحقق من كل تنزيل بمفتاح توقيع هذا التطبيق قبل تثبيته
settings-check-now = تحقّق الآن
settings-update-checking = جارٍ التحقق…
settings-update-current = لديك أحدث إصدار
update-ready = الإصدار { $version } جاهز
update-ready-detail = أعد التشغيل للتحديث، أو سيُثبَّت عند الخروج.
settings-updates-off-dev = التحديثات معطّلة في نسخ التطوير
update-development-build = { $version } (نسخة تطوير)
settings-look = الشكل
settings-theme = السمة
settings-theme-hint = «النظام» يتبع إعداد الوضع الفاتح/الداكن في ويندوز
settings-theme-system = النظام
settings-theme-light = فاتح
settings-theme-dark = داكن
settings-dark-panels = الألواح الداكنة
settings-dark-panels-hint = في المظهر الداكن، لوحة التفاصيل والبطاقات والقوائم: أغمق من النافذة، أو أفتح
settings-dark-panels-darker = أغمق
settings-dark-panels-lighter = أفتح
settings-accent = لون التمييز
settings-accent-hint = يُستخدم للتحديد والأزرار والإبراز
settings-code-colors = تلوين الكود
settings-code-colors-hint = يلوّن الكلمات المحجوزة والنصوص والأرقام والتعليقات في الكود، كل نوع بلون
accent-indigo = نيلي
accent-sky = سماوي
accent-emerald = زمردي
accent-amber = كهرماني
accent-rose = وردي
settings-list = قائمة
settings-layout = التخطيط
settings-layout-hint = الشبكة تعرض بطاقات، والقائمة تعرض صفوفًا، والتفاصيل تُبقي العنصر المحدد بجانب القائمة
settings-density = الكثافة
settings-density-hint = المضغوط يعرض عناصر أكثر بإخفاء السطر الثاني
settings-density-comfortable = مريح
settings-density-compact = مضغوط
settings-card-height = ارتفاع البطاقات
settings-card-height-hint = مدى ارتفاع بطاقات الشبكة
settings-card-height-same = متساوية
settings-card-height-fit = بقدر محتواها
settings-pinned-on-top = المثبتة في الأعلى
settings-pinned-on-top-hint = تظهر العناصر المثبتة أولًا أثناء التصفح، وتحتفظ نتائج البحث بترتيبها
settings-group-by-day = التجميع حسب اليوم
settings-group-by-day-hint = إظهار عناوين المثبتة واليوم وأمس… أثناء التصفح (لا أثناء البحث)
settings-recording = التسجيل
settings-how-long = مدة بقاء العناصر
settings-record = حفظ ما تنسخه
settings-record-hint = يُضاف كل ما تنسخه إلى السجل
settings-skip-secrets = تجاهل كلمات المرور ومفاتيح API
settings-skip-secrets-hint = لا تحفظ النسخ التي تبدو كلمة مرور أو مفتاح API أو رمزًا أو مفتاحًا خاصًا
note-title = ملاحظة مدير الحافظة
settings-screen-notes = ملاحظات على الشاشة
settings-screen-notes-hint = ملاحظة في زاوية الشاشة حين لا تُحفظ نسخة، أو حين لن تُحفظ النسخة التالية
settings-screen-notes-help = لا تأخذ لوحة المفاتيح أبدًا، وتبقى صامتة أثناء برنامج بملء الشاشة أو عرض تقديمي. انقرها لفتح النافذة، أو أغلقها بزر الإغلاق.
settings-never-kept = ما لا يُحفظ أبدًا
settings-skip-next = عدم تسجيل النسخة التالية
settings-skip-next-hint = اضغط هذا المفتاح قبل أن تنسخ شيئًا لا تريد حفظه، مثل كلمة مرور
settings-change-key = تغيير
settings-data-goes = أين تذهب بياناتك
settings-data-history = سجلك
settings-data-history-encrypted = مشفّر على هذا الجهاز
settings-data-history-local = على هذا الجهاز
settings-data-search = البحث بالمعنى
settings-data-reader = النص في الصور
settings-data-updates = التحقق من التحديثات
settings-data-off = متوقف
settings-data-on-pc = يبقى على هذا الجهاز
settings-data-sent = يُرسَل إلى { $host }
settings-data-windows = يقرؤه Windows على هذا الجهاز
settings-data-updates-on = ينزّل ملف الإصدار فقط، من GitHub
settings-backup = النسخ الاحتياطي
settings-backup-file = سجلك في ملف واحد
settings-backup-file-hint = كل عنصر مع وسومه وتثبيته وصوره، مقفلًا بكلمة مرور. لا تدخل فيه الإعدادات ولا مفاتيح API.
settings-backup-export = تصدير نسخة احتياطية…
settings-backup-import = استيراد نسخة احتياطية…
settings-backup-saving = جارٍ حفظ النسخة الاحتياطية · { $done } من { $total }
settings-backup-stop = إيقاف
settings-backup-checking = جارٍ فحص النسخة الاحتياطية…
settings-backup-restoring = جارٍ استعادة النسخة الاحتياطية · { $done } من { $total }
settings-pasting = اللصق
settings-reset-section = إعادة الضبط
settings-merge-duplicates = دمج النسخ المكررة
settings-merge-duplicates-hint = نسخ شيء موجود لديك ينقله إلى الأعلى بدلًا من إضافته مجددًا
settings-merge-trimmed = دمج النسخ التي لا تختلف إلا في المسافات حول النص
settings-merge-trimmed-hint = مثلًا: النص نفسه مع مسافة زائدة أو سطر فارغ قبله أو بعده
settings-trim-copied = إزالة المسافات حول النص
settings-trim-copied-hint = عندما ينسخ التطبيق عنصرًا أو يلصقه، تُحذف المسافات والأسطر الفارغة قبل نصه وبعده
settings-remove-markdown = إزالة علامات Markdown
settings-remove-markdown-hint = عندما ينسخ التطبيق نصًا أو يلصقه، تصبح العناوين والخط العريض والروابط وغيرها من علامات Markdown نصًا عاديًا
settings-remove-markdown-help = يحتفظ السجل بكل عنصر كما نسخته. تبقى العلامات داخل الكود، وتبقى الجداول كما هي.
settings-clean-ctrl-v = تنظيف ما يلصقه Ctrl+V أيضًا
settings-clean-ctrl-v-hint = عندما تضغط Ctrl+V في أي برنامج، يُلصق آخر ما نسخته بعد تنظيفه بالطرق التي شغّلتها أعلاه
settings-clean-ctrl-v-help = يبقى الكود كما نسخته، ويحتفظ النص المنسّق بتنسيقه ما لم تكن فيه علامات Markdown. أما اللصق من قائمة النقر بالزر الأيمن فيلصق النص كما كان حتى أول ضغطة على Ctrl+V.
settings-marks-to-remove = العلامات التي تُزال
settings-mark-headings = العناوين
settings-mark-bold-and-italic = الخط العريض والمائل
settings-mark-crossed-out = النص المشطوب
settings-mark-code = الكود
settings-mark-links-and-images = الروابط والصور
settings-mark-list-bullets = علامات القوائم
settings-mark-quotes = الاقتباسات
settings-mark-divider-lines = الخطوط الفاصلة
settings-reader-prompt = التعليمة
settings-reader-prompt-hint = ما يُطلب من النموذج مع كل صورة
settings-reader-prompt-help = يحصل كل نموذج على التعليمة نفسها في البداية، ويمكنك تغييرها. وقد يقرأ نموذج أفضل بالكلمات التي تذكرها بطاقته، مثل "OCR:" لـ PaddleOCR-VL.
settings-reader-send-question = هل تُرسل الصور التي تنسخها إلى { $host } لقراءتها؟ هذا الخادم ليس على هذا الجهاز.
settings-hide-window = إخفاء النافذة
settings-hide-window-hint = بعد نسخ عنصر، تختفي النافذة لتلصقه بنفسك. وعندما يلصق التطبيق عنك، تختفي النافذة دائمًا.
settings-keep-up-to = الاحتفاظ بما يصل إلى
settings-keep-up-to-hint = عند تجاوز العدد يُحذف الأقدم
settings-keep-up-to-help = لا تُحذف أبدًا العناصر المثبتة والموسومة والمسماة والملفات التي أضفتها.
settings-history-items = { $size } عنصر
settings-delete-older = حذف العناصر الأقدم من
settings-delete-older-hint = تحذف العناصر الأقدم من المدة التي تختارها
settings-delete-older-help = متوقف ما لم تختر مدة. تُحذف العناصر الأقدم عند مغادرة الإعدادات، ثم كل ساعة. لا تُحذف أبدًا العناصر المثبتة والموسومة والمسماة والملفات التي أضفتها.
settings-age-off = متوقف
settings-age-day = يوم واحد
settings-age-week = أسبوع واحد
settings-age-month = شهر واحد
settings-age-three-months = 3 أشهر
settings-age-year = سنة واحدة
settings-age-days =
    { $count ->
        [one] يوم واحد
        [two] يومان
        [few] { $count } أيام
        [many] { $count } يومًا
       *[other] { $count } يوم
    }
settings-rules = القواعد
settings-rules-help = لا تُسجَّل النسخ التي تطابقها قاعدة. البرنامج هو اسم ملفه، مثل chrome.exe؛ اتركه فارغًا لكل البرامج. اترك النمط فارغًا لتخطي كل ما يُنسخ من البرنامج.
settings-rule-program = البرنامج
settings-rule-pattern = النمط
settings-rule-regex = تعبير نمطي
settings-rule-regex-help = عند الإيقاف: * تعني أي نص و? تعني حرفًا واحدًا، ويجب أن يطابق النمط النسخة كلها، لذا *كلمة* تجد الكلمة في أي مكان. عند التشغيل: تعبير نمطي يُبحث عنه في أي مكان من النسخة.
settings-rule-delete = حذف هذه القاعدة
settings-rule-programs-title = البرامج في سجلك
settings-rule-add-other = نمط نصي، أو برنامج آخر
settings-rule-search = ابحث في البرامج
settings-rule-none-match = لا توجد برامج مطابقة
settings-rule-add = إضافة قاعدة
settings-rule-needs = أدخل برنامجًا أو نمطًا أو كليهما. حتى ذلك الحين لا تفعل هذه القاعدة شيئًا.
settings-rule-bad-pattern = لا يمكن استخدام هذا التعبير النمطي، لذا لا تفعل القاعدة شيئًا: { $error }
settings-licenses = التراخيص
settings-code-licenses = لغات تلوين الكود
settings-code-licenses-hint = يُلوَّن الكود في النسخ بلغات bat: أصحابها وتراخيصها
settings-storage = التخزين
settings-data-folder = مجلد البيانات
settings-data-folder-hint = يُحفظ السجل والصور والنماذج والإعدادات هنا، على هذا الجهاز فقط
settings-open = فتح
settings-log-file = ملف التشخيص
settings-log-file-hint = ما فعله التطبيق في هذه الجلسة، أرفقه عند الإبلاغ عن مشكلة
settings-bug-report = الإبلاغ عن خطأ
settings-bug-report-hint = ينسخ الإصدار وإصدار ويندوز وإعداداتك دون العناوين والمفاتيح، وآخر سطور ملف التشخيص
settings-bug-report-copy = انسخ التفاصيل
settings-show = إظهار
settings-stored = المخزَّن
settings-stored-counts =
    { $count ->
        [one] عنصر واحد
        [two] عنصران
        [few] { $count } عناصر
        [many] { $count } عنصرًا
       *[other] { $count } عنصر
    } · { $images ->
        [one] صورة واحدة
        [two] صورتان
        [few] { $images } صور
        [many] { $images } صورة
       *[other] { $images } صورة
    } · { $pinned ->
        [one] عنصر مثبت
        [two] عنصران مثبتان
        [few] { $pinned } عناصر مثبتة
        [many] { $pinned } عنصرًا مثبتًا
       *[other] { $pinned } عنصر مثبت
    }
settings-clear-history = مسح سجل الحافظة
settings-clear-history-hint = يحذف العناصر المنسوخة، وتبقى العناصر المثبتة والموسومة والمسماة والملفات التي أضفتها
settings-delete-items =
    { $count ->
        [one] حذف عنصر واحد
        [two] حذف عنصرين
        [few] حذف { $count } عناصر
        [many] حذف { $count } عنصرًا
       *[other] حذف { $count } عنصر
    }
settings-clear = مسح…
settings-reset-all = إعادة ضبط كل الإعدادات
settings-reset-all-hint = يعيد كل إعداد إلى قيمته الافتراضية. تبقى خوادمك المحفوظة وقواعدك
settings-reset-everything = إعادة ضبط الكل
settings-reset = إعادة ضبط…
settings-strictness-any = أي شيء ذي صلة
settings-strictness-close = قريب
settings-strictness-very-close = قريب جدًا
settings-strictness-custom = مخصص ({ $value })
settings-search = البحث
settings-search-mode = طريقة البحث
settings-search-mode-meaning-off = يبحث بالكلمات التي تكتبها، ولا يضر خطأ كتابة صغير
settings-search-mode-needs-meaning = يحتاج إلى البحث بالمعنى
settings-search-mode-help =
    ذكي: يجد العناصر التي تحتوي كلماتك والعناصر التي تحمل المعنى نفسه في قائمة واحدة.
    بالمعنى: بالمعنى فقط (يحتاج نموذج بحث).
    الكلمات نفسها: العناصر التي تحتوي ما تكتبه فقط.
settings-strictness = مدى قرب المعنى المطلوب
settings-strictness-hint = الخيارات الأشد تخفي التطابقات الأضعف، وتظهر مطابقات الكلمات نفسها دائمًا
settings-meaning-chip-ready = جاهز
settings-meaning-ready = يجد العناصر بمعناها
settings-meaning-chip-off = متوقف
settings-meaning-off = يجد البحث الكلمات فقط. شغّله لتجد «رحلة» أيضًا «طيران إلى جدة»
settings-meaning-chip-loading = جارٍ التحميل
settings-meaning-loading = جارٍ تشغيل نموذج البحث
settings-meaning-chip-not-set-up = غير مُعدّ
settings-meaning-none = لا يوجد نموذج للبحث بعد
settings-meaning-chip-not-working = لا يعمل
settings-meaning-unavailable = تحقق من خادم نموذج البحث
settings-meaning-silent = { $server } لا يجيب على { $host }. يواصل التطبيق المحاولة.
settings-meaning-silent-unnamed = الخادم على { $host } لا يجيب. يواصل التطبيق المحاولة.
settings-meaning-server-settings = إعدادات الخادم
settings-meaning-failing = لا يستطيع التطبيق استخدام الخادم الآن، ويحاول مجددًا من تلقاء نفسه
settings-read-chip-on = مفعّل
settings-read-not-yet = يقرأ النص في الصورة التالية التي تنسخها
settings-read-chip-working = يعمل
settings-read-works = قرأ النص في آخر صورة
settings-read-failing = تعذّرت قراءة آخر صورة
settings-try-again = حاول مجددًا
settings-meaning-spoken = { $state }. { $line }
settings-meaning-section = البحث بالمعنى
settings-meaning-switch = استخدام البحث بالمعنى
settings-advanced = خيارات متقدمة
settings-read-section = قراءة النص في الصور
settings-servers-section = الخوادم المحفوظة
settings-read-engine = يقرأ النص
settings-search-engine-help = عند الإيقاف: البحث بالكلمات فقط، مع النص الموجود في الصور. عند التشغيل: نموذج على أحد خوادمك، على هذا الحاسوب أو على غيره، يجد العناصر بالمعنى أيضًا.
settings-read-engine-hint = يقرأ الكلمات في لقطات الشاشة والصور، ليجدها البحث
settings-read-engine-help = يقرأ Windows اللغات المثبتة فيه، ومنها العربية إن كانت مثبتة. خادمك: نموذج رؤية على أحد خوادمك.
settings-engine-off = معطّل
settings-engine-windows = Windows
settings-engine-server = خادمك
settings-model = النموذج
settings-search-model-hint = يُطبَّق فورًا، ولكل نموذج بيانات بحثه، فتكون العودة إليه فورية
settings-read-model-hint = يقرأ النص في الصور التي تُنسخ من الآن، وتبقى الصور المقروءة بنصها
settings-model-choose = اختر نموذجًا
settings-model-on-server = { $model } · { $server }
settings-model-on-server-only = على الخادم
settings-found-title = برامج النماذج على هذا الجهاز
settings-found-running = يعمل { $server } على هذا الجهاز
settings-found-search = بحث
settings-found-use = استخدام
settings-found-add = إضافة
settings-found-needs-key = يحتاج مفتاح API الخاص به
settings-program-installed = { $server } مثبّت
settings-program-not-running = لا يعمل الآن
settings-program-waiting = في انتظار خادمه على المنفذ { $port }
settings-program-look = البحث عن { $server } على هذا الجهاز
settings-program-off-note = لا يبحث التطبيق عن خادمه
settings-program-llama-command = شغّله بهذا الأمر؛ ينزّل نموذج بحث في أول مرة. ويجد التطبيق الخادم بنفسه.
settings-program-llama-command-read = شغّله بهذا الأمر؛ ينزّل نموذج قراءة في أول مرة. ويجد التطبيق الخادم بنفسه.
settings-program-command = شغّل خادمه بهذا الأمر. ويجد التطبيق الخادم بنفسه.
settings-program-open = افتح { $server }؛ ويجد التطبيق خادمه بنفسه.
settings-programs-to-download = برامج أخرى تشغّل النماذج
settings-program-download = تنزيل
settings-program-guide = الدليل
settings-program-vllm = يعمل في Linux أو WSL
settings-model-add-server = إضافة خادم…
settings-model-show-all = عرض كل النماذج
settings-model-show-fitting = عرض نماذج هذه المهمة فقط
settings-model-none-read = لا يوجد نموذج قراءة بعد. أضف خادمًا، ثم نموذج قراءة عليه.
settings-read-off-note = لا يُقرأ النص في الصور، لذا تُوجد الصور بالمعنى فقط، إن كان نموذج البحث يقبل الصور.
settings-read-windows-note = يستخدم اللغات المثبتة في Windows.
settings-servers-none = لا توجد خوادم بعد. أضف الخادم الذي تعمل عليه نماذجك: llama.cpp أو Ollama أو LM Studio أو vLLM أو Unsloth أو OpenRouter أو غيرها.
settings-server-add = إضافة خادم
settings-server-edit = تعديل
settings-server-connected = متصل
settings-server-silent = لا يجيب
settings-server-silent-in-use = مستخدم ولا يجيب
settings-server-needs-key = يحتاج إلى مفتاح API
settings-server-not-saved = لم يُحفظ
settings-server-discard = تجاهل التغييرات
settings-server-models-count =
    { $count ->
        [one] نموذج واحد
        [two] نموذجان
        [few] { $count } نماذج
        [many] { $count } نموذجًا
       *[other] { $count } نموذج
    }
settings-server-back = العودة إلى الخوادم
settings-server-add-title = إضافة خادم
settings-server-edit-title = تعديل الخادم
settings-server-kind = النوع
server-kind-other = غير ذلك
settings-server-name = الاسم
settings-server-name-hint = ما تسمي به القوائم وشريط الحالة هذا الخادم
settings-server-test-connection = اختبار الاتصال
settings-server-found =
    { $count ->
        [one] متصل · وُجد نموذج واحد
        [two] متصل · وُجد نموذجان
        [few] متصل · وُجدت { $count } نماذج
        [many] متصل · وُجد { $count } نموذجًا
       *[other] متصل · وُجد { $count } نموذج
    }
settings-server-needed = مطلوب
settings-server-models-section = النماذج
settings-server-no-models = لا توجد نماذج بعد. أضف التي تستخدمها على هذا الخادم.
settings-model-add-search = إضافة نموذج بحث
settings-model-add-read = إضافة نموذج قراءة
settings-model-job-search = بحث
settings-model-job-read = قراءة النص
settings-model-open = فتح إعدادات النموذج
settings-model-close = إغلاق إعدادات النموذج
settings-model-remove = إزالة هذا النموذج
settings-model-test = اختبار
settings-model-test-help = يرسل إلى النموذج نصًا قصيرًا للاختبار، وصورة اختبار إن كان يقرأ النص أو كان «إرسال الصور» مفعّلًا، ويعرض ما يعود. لا يُرسَل شيء من سجلك.
settings-model-testing = جارٍ اختبار النموذج…
settings-model-test-search = يعمل · { $size } رقمًا في كل متجه · { $seconds } ث
settings-model-test-multi = يعمل · { $vectors } متجهات من { $size } رقمًا · { $seconds } ث
settings-model-test-read = قرأ: «{ $text }» · { $seconds } ث
settings-model-test-images = الصور تعمل
settings-model-test-no-images = لا يقبل الصور: «{ $said }». أوقف «إرسال الصور».
settings-model-test-images-failed = فشلت صورة الاختبار: { $error }
settings-model-on-the-server = النموذج على الخادم
settings-model-on-the-server-hint = اسم النموذج على الخادم
settings-model-on-the-server-help = اختر واحدًا مما يعرضه، أو اكتب اسمًا لا يعرضه. اتركه فارغًا لنموذج الخادم الافتراضي.
settings-model-name = الاسم في القوائم
settings-model-name-hint = اسم قصير للقوائم وشريط الحالة، اتركه فارغًا ليظهر اسم النموذج
settings-model-fill = املأ التفاصيل
settings-model-fill-help = يبحث عن النموذج في models.dev، وهي قائمة عامة لنماذج الذكاء الاصطناعي، ويملأ اسمه. وتُملأ أيضًا التعليمات والإعدادات التي تحتاجها النماذج المعروفة. لا يُرسَل شيء من سجلك.
settings-model-fill-looking = جارٍ البحث عنه في models.dev…
settings-model-fill-found = models.dev: { $name }، يأخذ حتى { $tokens } رمز.
settings-model-fill-found-no-limit = models.dev: { $name }.
settings-model-fill-not-found = لا يذكر models.dev هذا النموذج.
settings-model-fill-server-name = لا يذكر models.dev هذا النموذج؛ ويسمّيه الخادم { $name }.
settings-model-fill-prompts = مُلئت التعليمات التي دُرِّب عليها هذا النموذج.
settings-model-fill-images = يأخذ الصور أيضًا: فعّل «إرسال الصور» إن كان خادمك يأخذها.
settings-model-fill-no-images = لا يأخذ الصور، لذا لا يستطيع قراءة النص فيها.
settings-model-fill-needs-name = اكتب اسم النموذج أولًا.
settings-server-in-use-removed = نموذج مستخدم لم يعد على هذا الخادم: الحفظ يوقف عمله.
settings-server-send-and-save = إرسال وحفظ
settings-server-save = حفظ
settings-server-save-and-use = حفظ واستخدام
settings-server-delete = حذف الخادم
settings-server-delete-question = هل تحذف { $name } ونماذجه؟
settings-server-delete-confirm = حذف
settings-server-delete-search-off = البحث بالمعنى يستخدم نموذجًا على هذا الخادم، لذا سيتوقف.
settings-server-delete-read-windows = النص في الصور يُقرأ بنموذج على هذا الخادم، لذا سيقرؤه Windows من جديد.
settings-server-delete-read-off = النص في الصور يُقرأ بنموذج على هذا الخادم، لذا ستتوقف القراءة.
settings-server-needs-address = اكتب عنوان الخادم لحفظه.
settings-vector-all = كامل
settings-server-address = عنوان الخادم
settings-server-address-hint = عنوان الخادم، ويكون عادةً منتهيًا بـ ‎/v1
settings-server-remote = يُرسَل ما تنسخه إلى { $host } لفهرسته، لأن هذا الخادم ليس على هذا الجهاز.
settings-server-remote-http = يُرسَل ما تنسخه إلى { $host } لفهرسته، لأن هذا الخادم ليس على هذا الجهاز. العنوان يبدأ بـ http، لذا يُنقل دون تشفير.
settings-server-send-question = هل تُرسل سجلك كله إلى { $host } لفهرسته؟ هذا الخادم ليس على هذا الجهاز.
settings-server-send = إرسال
settings-server-send-cancel = إلغاء
settings-server-key = مفتاح API
settings-server-key-hint = فقط إن طلبه خادمك
settings-server-key-help = يُرسل كرمز Bearer ويُحفظ على هذا الجهاز فقط.
settings-server-hide-key = إخفاء المفتاح
settings-server-show-key = إظهار المفتاح
settings-server-private = مزوّدون لا يحتفظون بالبيانات فقط
settings-server-private-hint = يرسل OpenRouter عناصرك فقط إلى مزوّدين لا يحتفظون بها ولا يدرّبون عليها
settings-server-private-help = لا يقدّم النماذج المجانية إلا مزوّدون قد يحتفظون بما يصلهم أو يدرّبون عليه، لذا تحتاج إلى إيقاف هذا الخيار. وعندها قد يحتفظ هؤلاء المزوّدون بالنصوص والصور التي تنسخها.
settings-copy-error = نسخ الرسالة
settings-copy-command = نسخ الأمر
settings-server-optional = اختياري
settings-server-models = النماذج التي يعرضها الخادم
settings-model-search = ابحث في النماذج
settings-model-none-match = لا توجد نماذج مطابقة
settings-server-default = الافتراضي للخادم
settings-server-default-hint = الافتراضي: { $model }
settings-server-checking = جارٍ التحقق من الخادم…
settings-server-use-studio-address = استخدم عنوان Unsloth Studio
settings-server-query-prompt = عبارة الاستعلام
settings-server-query-prompt-hint = نص يوضع قبل ما تبحث عنه (EmbeddingGemma: «task: search result | query: »)
settings-server-none = لا شيء
settings-server-item-prompt = عبارة العنصر
settings-server-item-prompt-hint = نص يوضع قبل كل عنصر عند فهرسته (EmbeddingGemma: «title: none | text: »)
settings-server-vector-size = حجم المتجه
settings-server-vector-size-hint = كم رقمًا يُبقى من كل متجه
settings-server-vector-size-help = الأقل يستهلك ذاكرة أقل ويبحث أسرع، بجودة أقل قليلًا؛ ولا تبقى جيدة بعد التقصير إلا نماذج Matryoshka مثل EmbeddingGemma وnomic-embed وtext-embedding-3 من OpenAI. يعرض الاختبار كم رقمًا يعطي النموذج.
settings-server-images = إرسال الصور
settings-server-images-hint = أرسل الصور المنسوخة أيضًا، للنماذج التي تفهم الصور
settings-server-images-help = مثل CLIP وSigLIP وBiUltraVBERT، أو EmbeddingGemma 2 مع ملف mmproj، على خادم يأخذ الصور. وإلا فتُوجد الصور بالنص الذي فيها.
settings-server-hf = أو اسم النموذج على Hugging Face
settings-server-hf-hint = مثل ggml-org/GLM-OCR-GGUF: ينزّله llama-server في أول مرة، ويُستخدم بدل الملف
settings-server-command = أمر تشغيل llama-server
settings-server-command-note = لا يشغّل التطبيق llama-server. نفّذ هذا الأمر في نافذة الأوامر واتركها مفتوحة ما دمت تستخدم النموذج.
settings-server-one-model = يشغّل llama-server نموذجًا واحدًا فقط. لتشغيل نموذج للبحث ونموذج للقراءة، احفظهما خادمَي llama.cpp منفصلين، لكل منهما منفذه.
settings-server-program = برنامج llama-server
settings-server-program-hint = فقط إن لم يكن llama-server في PATH: الملف llama-server.exe من إصدار llama.cpp
settings-server-model-file = ملف النموذج (‎.gguf)
settings-server-projector = مُسقِط الصور (‎.gguf)
settings-server-projector-hint = ملف mmproj اختياري، للنماذج التي تضمّن الصور
settings-server-extra-args = وسائط إضافية
settings-server-extra-args-hint = تُضاف إلى آخر الأمر
settings-server-extra-args-help = في الأمر ما تحتاجه مهمة النموذج: ‎--embeddings و‎--pooling mean ومساحة للعنصر لنموذج البحث، و‎-c 8192 لنموذج القراءة. والوسيط الذي تكتبه هنا يحل محل وسيط التطبيق.
settings-shortcuts-global = في أي مكان في ويندوز
settings-shortcut-popup = فتح النافذة السريعة
settings-shortcut-popup-hint = نافذة صغيرة حيث تكتب، أو عند مؤشر الماوس: ابحث، ثم الصق في البرنامج الذي أنت فيه
settings-shortcut-window = فتح النافذة الكاملة
settings-shortcut-window-hint = النافذة التي فيها كل شيء: عوامل التصفية والتفاصيل والإعدادات
settings-shortcut-ignore = لا تسجّل النسخة التالية
settings-shortcut-ignore-hint = اضغطه قبل نسخ شيء خاص، فتُتجاهل النسخة التالية
settings-shortcut-order = لصق العنصر التالي بالترتيب
settings-shortcut-order-hint = حدد عدة عناصر ثم اضغط الاختصار للبدء، وبعدها تلصق كل ضغطة العنصر التالي. وعندما لا تنتظر أي عناصر، يبقى الاختصار للبرامج الأخرى
settings-shortcut-win-v = فتح النافذة السريعة بالاختصار Win+V
settings-shortcut-win-v-hint = بدلًا من محفوظات الحافظة في ويندوز
settings-shortcut-win-v-help = يبقى اختصار Win+V الخاص بويندوز معطّلًا ما دام هذا مفعّلًا، حتى والتطبيق مغلق. يقرأ مستكشف ويندوز هذا عند بدئه، لذلك يعمل التغيير بعد إعادة تشغيله أو في المرة التالية التي تسجّل فيها الدخول. إيقاف هذا، أو إزالة التطبيق، يعيد Win+V إلى ويندوز.
settings-win-v-waiting = يعمل بعد إعادة تشغيل مستكشف ويندوز
settings-win-v-restart = إعادة تشغيل مستكشف ويندوز
settings-win-v-start-at-sign-in = يفتح Win+V النافذة السريعة فقط والتطبيق يعمل. فعّل «التشغيل عند تسجيل الدخول» في صفحة «عام» ليكون جاهزًا كل مرة.
settings-shortcut-not-usable = غير صالح
settings-shortcut-taken = يستخدمه تطبيق آخر
settings-shortcuts-local = داخل التطبيق
settings-shortcut-paste = لصق العنصر المحدد في البرنامج الذي كنت تستخدمه
settings-shortcut-paste-hint = يعمل هذا إذا فُتحت النافذة بالاختصار
settings-shortcut-paste-help = وفي غير ذلك، ومع البرامج التي تعمل كمسؤول، يُنسخ العنصر فقط.
settings-shortcut-paste-plain = لصق العنصر المحدد نصًا عاديًا، أو لصق النص الموجود في الصورة
settings-shortcut-copy-only = نسخ العنصر المحدد دون لصقه
settings-shortcut-pin = تثبيت أو إلغاء التثبيت
settings-shortcut-name = تسمية العنصر المحدد
settings-shortcut-new-text = كتابة نص جديد يبقى مثبّتًا
settings-shortcut-delete = حذف
settings-shortcut-delete-plain = حذف، والبحث فارغ
settings-shortcut-tag = إضافة وسم
settings-shortcut-view = التبديل بين الشبكة والقائمة والتفاصيل
settings-shortcut-details = فتح التفاصيل
settings-shortcut-used-twice = مستخدم مرتين
settings-shortcut-built-in-clash = مفتاح مدمج
settings-shortcut-move = التنقل في القائمة
settings-shortcut-move-grid = التنقل بين البطاقات في الشبكة
settings-shortcut-popup-kinds = عرض نوع واحد في النافذة السريعة، والبحث فارغ
settings-shortcut-quick-paste = لصق أحد العناصر التسعة الأولى
settings-shortcut-undo-delete = استعادة ما حُذف للتو
settings-shortcut-select-one-more = تحديد عنصر آخر، أو إلغاء تحديده
settings-shortcut-select-up-to = تحديد كل العناصر حتى العنصر الذي تنقره
settings-shortcut-select-next = تحديد العنصر التالي أو السابق أيضًا
settings-shortcut-select-all = تحديد كل العناصر الظاهرة
keys-click = نقرة
settings-shortcut-menu = فتح قائمة العنصر المحدد
settings-shortcut-full-screen = عرض الصورة المحددة بملء الشاشة
settings-shortcut-keys = عرض كل المفاتيح
settings-shortcut-escape = إغلاق التفاصيل أو مسح البحث أو الإخفاء
settings-shortcut-built-in = مدمج، لا يمكن تغييره
settings-shortcuts-fixed = مفاتيح ثابتة
settings-shortcuts-note = انقر اختصارًا ثم اضغط المفاتيح الجديدة. Backspace للتعطيل، وEsc للإلغاء.

## The window that asks for a backup's password, and the backup's file

backup-export-title = قفل النسخة الاحتياطية بكلمة مرور
backup-restore-title = استعادة النسخة الاحتياطية
backup-password = كلمة المرور
backup-password-again = كلمة المرور مرة أخرى
backup-show-password = إظهار كلمة المرور
backup-hide-password = إخفاء كلمة المرور
backup-password-short =
    { $count ->
        [one] استخدم حرفًا واحدًا على الأقل.
        [two] استخدم حرفين على الأقل.
        [few] استخدم { $count } أحرف على الأقل.
        [many] استخدم { $count } حرفًا على الأقل.
       *[other] استخدم { $count } حرف على الأقل.
    }
backup-passwords-differ = كلمتا المرور غير متطابقتين.
backup-forget-warning = إذا نسيت كلمة المرور، فلن يستطيع أحد فتح هذه النسخة الاحتياطية.
backup-export-next = حفظ النسخة الاحتياطية…
backup-restore-start = استعادة
backup-checking = جارٍ التحقق من كلمة المرور…
backup-refused = كلمة المرور خاطئة، أو تغيّر الملف أو تلف.
# The name a new backup's file gets; the date is like 2026-11-17.
backup-file-name = سجل الحافظة { $date }
backup-file-type = نسخة احتياطية من مدير الحافظة
backup-all-files = كل الملفات

## Errors, statuses, messages and the tray icon

error-saving-item = تعذّر حفظ العنصر: { $error }
error-saving-image = تعذّر حفظ الصورة: { $error }
error-saving-settings = تعذّر حفظ الإعدادات: { $error }
error-deleting = تعذّر الحذف: { $error }
error-copying = تعذّر النسخ: { $error }
error-clipboard-busy = تعذّر النسخ: برنامج آخر يُبقي الحافظة مفتوحة. حاول مرة أخرى.
error-opening-folder = تعذّر فتح المجلد: { $error }
error-opening-in-photos = تعذّر فتح الصورة في تطبيق الصور: { $error }
error-private-browser = تعذّر فتح نافذة خاصة في المتصفح.
error-not-a-file = هذا المسار ليس ملفًا عاديًا.
error-file-too-large = حجم الملف أكبر من 256 كيلوبايت.
error-file-too-large-hash = حجم الملف أكبر من 64 ميجابايت.
error-no-editor = لم يُعثر على محرر كود مدعوم (VS Code أو Cursor).
error-no-target-window = افتح برنامجًا آخر أولًا لكتابة النص فيه.
error-background-crash = توقفت مهمة في الخلفية بسبب خطأ. التفاصيل في ملف التشخيص.
error-tray-unavailable = أيقونة علبة النظام غير متاحة: { $error }
error-start-at-sign-in = تعذّر تغيير «التشغيل عند تسجيل الدخول»: { $error }
error-hotkeys-unavailable = الاختصارات التي تعمل في أي مكان في ويندوز غير متاحة: { $error }
error-hotkey-taken = الاختصار { $keys } يستخدمه تطبيق آخر أو ويندوز. اختر مفاتيح أخرى في الإعدادات، الاختصارات واللصق.
error-hotkey-invalid = لا يمكن استخدام الاختصار { $keys }: { $error }
error-win-v-full = قائمة ويندوز لاختصارات Win المعطّلة ممتلئة، لذلك لا يستطيع Win+V فتح النافذة السريعة.
error-win-v-registry = تعذّر تغيير إعداد Win+V في ويندوز: { $error }
error-win-v-restart = تعذّرت إعادة تشغيل مستكشف ويندوز. إن اختفى شريط المهام، فاضغط Ctrl+Shift+Esc واختر «تشغيل مهمة جديدة» واكتب explorer. وإلا فسجّل الخروج ثم الدخول ليعمل تغيير Win+V.
error-win-v-restart-elevated = يعمل التطبيق كمسؤول، لذلك لا يعيد تشغيل مستكشف ويندوز. سجّل الخروج ثم الدخول ليعمل تغيير Win+V.
error-win-v-restart-shell = شريط المهام عندك لا يشغّله مستكشف ويندوز، لذلك لا يعيد التطبيق تشغيله. سجّل الخروج ثم الدخول ليعمل تغيير Win+V.
error-indexing-skipped = تعذّرت فهرسة عنصر، فتم تخطيه.
error-indexing = تعذّرت فهرسة العناصر للبحث بالمعنى: { $error }
error-query-embedding = تعذّر البحث بالمعنى: { $error }
error-model = تعذّر تحميل نموذج البحث: { $error }
error-model-test = فشل الاختبار: { $error }
error-models-dev = تعذّر البحث عن النموذج في models.dev: { $error }
error-ocr-unavailable = تعذّرت قراءة النص في الصور: { $error }
error-server-unreachable = تعذّر الوصول إلى الخادم على { $host }. تأكد من أنه يعمل ومن صحة عنوانه.
error-server-needs-key = يحتاج الخادم إلى مفتاح API، أو أن المفتاح غير صحيح. راجع المفتاح في إعدادات الخادم.
error-server-needs-key-said = رفض الخادم المفتاح أو هذا النموذج: «{ $said }». راجع المفتاح في إعدادات الخادم.
error-server-not-found = لا يعرف الخادم هذا العنوان أو هذا النموذج: «{ $said }»
error-server-refused = رفض الخادم الطلب: «{ $said }»
error-server-failed = فشل الخادم (الخطأ { $status }): «{ $said }»
error-server-no-images = لا يقبل الخادم الصور: «{ $said }»
error-server-no-models = لا يقدّم الخادم أي نماذج.
error-server-bad-answer = جاء رد الخادم على غير ما يتوقعه التطبيق.
error-server-other-program = يستخدم برنامج آخر، «{ $program }»، العنوان { $host }، وليس Unsloth Studio. تأكد من أن Unsloth Studio يعمل، وضع العنوان الذي يعرضه في إعدادات الخادم.
error-server-other-program-studio = يستخدم برنامج آخر، «{ $program }»، العنوان { $host }، وليس Unsloth Studio. يعمل Unsloth Studio على { $studio }: ضع هذا العنوان في إعدادات الخادم.
error-server-unnamed-program = يستخدم برنامج آخر العنوان { $host }، وليس Unsloth Studio. تأكد من أن Unsloth Studio يعمل، وضع العنوان الذي يعرضه في إعدادات الخادم.
error-server-unnamed-program-studio = يستخدم برنامج آخر العنوان { $host }، وليس Unsloth Studio. يعمل Unsloth Studio على { $studio }: ضع هذا العنوان في إعدادات الخادم.
error-server-studio-moved = لا يجيب أي برنامج على { $host }، لكن Unsloth Studio يعمل على { $studio }: ضع هذا العنوان في إعدادات الخادم.
error-settings-unreadable = تعذّرت قراءة الإعدادات ({ $error }). يستخدم التطبيق الآن الإعدادات الافتراضية. حُفظ الملف القديم باسم { $copy }
error-settings-unreadable-no-copy = تعذّرت قراءة الإعدادات ({ $error }). يستخدم التطبيق الآن الإعدادات الافتراضية. وتعذّر نسخ الملف القديم أيضًا: { $reason }
error-history-moved-aside = تعذّر فتح سجلك، فبدأ سجل جديد فارغ. حُفظ السجل القديم باسم { $file }
error-start-failed = تعذّر تشغيل مدير الحافظة.
status-connecting = جارٍ الاتصال بـ { $host }…
toast-copied = تم النسخ
toast-copied-admin = تم النسخ. ذلك البرنامج يعمل كمسؤول، لذا لا يسمح Windows لهذا التطبيق باللصق فيه. اضغط Ctrl+V هناك.
toast-copied-text = تم نسخ النص
toast-paste-failed = تم النسخ. اضغط Ctrl+V للصق.
toast-saved = تم الحفظ
toast-new-text = تم الحفظ والتثبيت
toast-deleted = تم الحذف
toast-updated = تم التحديث إلى الإصدار { $version }
toast-update-rolled-back = لم يعمل التحديث إلى الإصدار { $version }، فعاد الإصدار السابق.
toast-update-rolled-back-detail = لن يثبّت التطبيق الإصدار { $version } مرة أخرى من تلقاء نفسه.
toast-launcher-gone = لم يعد التطبيق يشغّل llama-server. شغّله بهذا الأمر:
toast-copy-command = نسخ الأمر
toast-pinned-group =
    { $count ->
        [one] تم تثبيت عنصر واحد
        [two] تم تثبيت عنصرين
        [few] تم تثبيت { $count } عناصر
        [many] تم تثبيت { $count } عنصرًا
       *[other] تم تثبيت { $count } عنصر
    }
toast-unpinned-group =
    { $count ->
        [one] تم إلغاء تثبيت عنصر واحد
        [two] تم إلغاء تثبيت عنصرين
        [few] تم إلغاء تثبيت { $count } عناصر
        [many] تم إلغاء تثبيت { $count } عنصرًا
       *[other] تم إلغاء تثبيت { $count } عنصر
    }
toast-deleted-group =
    { $count ->
        [one] تم حذف عنصر واحد
        [two] تم حذف عنصرين
        [few] تم حذف { $count } عناصر
        [many] تم حذف { $count } عنصرًا
       *[other] تم حذف { $count } عنصر
    }
toast-copied-group =
    { $count ->
        [one] تم نسخ عنصر واحد
        [two] تم نسخ عنصرين معًا
        [few] تم نسخ { $count } عناصر معًا
        [many] تم نسخ { $count } عنصرًا معًا
       *[other] تم نسخ { $count } عنصر معًا
    }
toast-copied-group-pictures =
    { $count ->
        [one] تم نسخ عنصر واحد
        [two] تم نسخ عنصرين معًا
        [few] تم نسخ { $count } عناصر معًا
        [many] تم نسخ { $count } عنصرًا معًا
       *[other] تم نسخ { $count } عنصر معًا
    }، دون { $pictures ->
        [one] صورة واحدة
        [two] صورتين
        [few] { $pictures } صور
        [many] { $pictures } صورة
       *[other] { $pictures } صورة
    }
toast-pictures-not-together = لا يمكن نسخ الصور معًا
toast-tag-added-group =
    { $count ->
        [one] تمت إضافة #{ $tag } إلى عنصر واحد
        [two] تمت إضافة #{ $tag } إلى عنصرين
        [few] تمت إضافة #{ $tag } إلى { $count } عناصر
        [many] تمت إضافة #{ $tag } إلى { $count } عنصرًا
       *[other] تمت إضافة #{ $tag } إلى { $count } عنصر
    }
toast-deleted-key = تم الحذف. في المرة القادمة: { $keys }
toast-deleted-key-alone = تم الحذف. في المرة القادمة: المفتاح Delete
toast-copied-key = تم النسخ. في المرة القادمة: { $keys }
toast-pinned-key = تم التثبيت. في المرة القادمة: { $keys }
toast-unpinned-key = تم إلغاء التثبيت. في المرة القادمة: { $keys }
toast-imported =
    { $count ->
        [one] تم استيراد ملف واحد
        [two] تم استيراد ملفين
        [few] تم استيراد { $count } ملفات
        [many] تم استيراد { $count } ملفًا
       *[other] تم استيراد { $count } ملف
    }
toast-backup-saved =
    { $count ->
        [one] تم حفظ عنصر واحد في النسخة الاحتياطية
        [two] تم حفظ عنصرين في النسخة الاحتياطية
        [few] تم حفظ { $count } عناصر في النسخة الاحتياطية
        [many] تم حفظ { $count } عنصرًا في النسخة الاحتياطية
       *[other] تم حفظ { $count } عنصر في النسخة الاحتياطية
    }
toast-backup-restored =
    { $count ->
        [0] لا جديد لإضافته من النسخة الاحتياطية
        [one] تمت إضافة عنصر واحد من النسخة الاحتياطية
        [two] تمت إضافة عنصرين من النسخة الاحتياطية
        [few] تمت إضافة { $count } عناصر من النسخة الاحتياطية
        [many] تمت إضافة { $count } عنصرًا من النسخة الاحتياطية
       *[other] تمت إضافة { $count } عنصر من النسخة الاحتياطية
    }
toast-backup-stopped = توقفت النسخة الاحتياطية؛ لم يُحفظ أي ملف
toast-backup-restore-stopped =
    { $count ->
        [0] توقفت الاستعادة؛ لم يُضف شيء
        [one] توقفت الاستعادة بعد إضافة عنصر واحد
        [two] توقفت الاستعادة بعد إضافة عنصرين
        [few] توقفت الاستعادة بعد إضافة { $count } عناصر
        [many] توقفت الاستعادة بعد إضافة { $count } عنصرًا
       *[other] توقفت الاستعادة بعد إضافة { $count } عنصر
    }
toast-backup-skipped =
    { $count ->
        [0] لم يكن أي منها في سجلك من قبل
        [one] كان عنصر واحد في سجلك من قبل، فتم تخطيه
        [two] كان عنصران في سجلك من قبل، فتم تخطيهما
        [few] كانت { $count } عناصر في سجلك من قبل، فتم تخطيها
        [many] كان { $count } عنصرًا في سجلك من قبل، فتم تخطيها
       *[other] كان { $count } عنصر في سجلك من قبل، فتم تخطيها
    }
toast-backup-not-saved = تعذّر حفظ النسخة الاحتياطية
toast-backup-not-restored = تعذّرت استعادة النسخة الاحتياطية
toast-backup-refused = تعذّر فتح هذه النسخة الاحتياطية: كلمة المرور خاطئة، أو تغيّر الملف أو تلف.
toast-backup-not-a-backup = هذا الملف ليس نسخة احتياطية من مدير الحافظة.
toast-backup-newer = أنشأ هذه النسخة الاحتياطية إصدارٌ أحدث من التطبيق. حدّث التطبيق لتستعيدها.
toast-history-moved-aside = تعذّر فتح سجلك، فبدأ سجل جديد فارغ.
toast-history-kept-as = حُفظ السجل القديم في مجلد البيانات باسم { $file }
toast-restore-backup = استعادة من نسخة احتياطية…
toast-pruned-age =
    { $count ->
        [one] حُذف عنصر واحد أقدم من { $age }
        [two] حُذف عنصران أقدم من { $age }
        [few] حُذف { $count } عناصر أقدم من { $age }
        [many] حُذف { $count } عنصرًا أقدم من { $age }
       *[other] حُذف { $count } عنصر أقدم من { $age }
    }
toast-pruned-limit =
    { $count ->
        [one] حُذف عنصر واحد تجاوز حد السجل
        [two] حُذف عنصران تجاوزا حد السجل
        [few] حُذف { $count } عناصر تجاوزت حد السجل
        [many] حُذف { $count } عنصرًا تجاوز حد السجل
       *[other] حُذف { $count } عنصر تجاوز حد السجل
    }
toast-cleared =
    { $count ->
        [one] تم مسح عنصر واحد
        [two] تم مسح عنصرين
        [few] تم مسح { $count } عناصر
        [many] تم مسح { $count } عنصرًا
       *[other] تم مسح { $count } عنصر
    }
toast-rule-deleted = حُذفت القاعدة
toast-tag-removed =
    { $count ->
        [one] أُزيل #{ $tag } من عنصر واحد
        [two] أُزيل #{ $tag } من عنصرين
        [few] أُزيل #{ $tag } من { $count } عناصر
        [many] أُزيل #{ $tag } من { $count } عنصرًا
       *[other] أُزيل #{ $tag } من { $count } عنصر
    }
toast-skipped-private = لم يُحفظ: وُسم بأنه خاص
toast-skipped-by = وسمه { $program }
toast-skipped-from = من { $program }
toast-skipped-password = لم يُحفظ: كلمة مرور
toast-skipped-api-key = لم يُحفظ: مفتاح API
toast-skipped-sign-in = لم يُحفظ: رمز تسجيل دخول
toast-skipped-private-key = لم يُحفظ: مفتاح خاص
toast-skipped-link = لم يُحفظ: رابط فيه كلمة مرور
toast-skipped-key = لم يُحفظ: مفتاح
toast-hint-characters =
    { $count ->
        [one] حرف واحد
        [two] حرفان
        [few] { $count } أحرف
        [many] { $count } حرفًا
       *[other] { $count } حرف
    }
toast-skipped-rule = لم يُحفظ: إحدى قواعدك تتخطاه
toast-never-record-question = عدم التسجيل أبدًا من { $app }؟ لن تُحفظ النسخ منه.
toast-never-record = عدم التسجيل أبدًا
toast-app-ignored = لن تُسجَّل النسخ من { $app }. يمكنك حذف القاعدة من الإعدادات، الخصوصية.
toast-win-v-restart-question = إعادة تشغيل مستكشف ويندوز الآن ليفتح Win+V النافذة السريعة؟ يختفي شريط المهام بضع ثوانٍ.
toast-win-v-give-back-question = إعادة تشغيل مستكشف ويندوز الآن لإعادة Win+V إلى ويندوز؟ يختفي شريط المهام بضع ثوانٍ.
toast-win-v-restart = إعادة تشغيل مستكشف ويندوز
toast-win-v-restarting = جارٍ إعادة تشغيل مستكشف ويندوز…
toast-win-v-ready = يفتح Win+V النافذة السريعة الآن
toast-win-v-given-back = يفتح Win+V محفوظات الحافظة في ويندوز من جديد
tray-show = إظهار مدير الحافظة
tray-pause-recording = إيقاف التسجيل مؤقتًا
tray-resume-recording = استئناف التسجيل
tray-quit = خروج
tray-tooltip-paused = مدير الحافظة · التسجيل متوقف

## النافذة السريعة وفلاتر البحث والتعديل المباشر والبطاقات
popup-title = اللصق السريع — مدير الحافظة
popup-pasting-into = اللصق في { $app }
popup-ready-to-paste = جاهز للصق
search-mode-words-fuzzy = بالكلمات
details-edit = تعديل
details-save = حفظ
details-cancel = إلغاء
details-strip-markdown = إزالة Markdown
details-trim-whitespace = قص المسافات
details-copy-color = نسخ { $value }
details-matches =
    { $count ->
        [one] تطابق واحد
        [two] تطابقان
        [few] { $count } تطابقات
        [many] { $count } تطابقًا
       *[other] { $count } تطابق
    }
item-edit = تعديل النص
item-strip-markdown = إزالة Markdown
item-trim-whitespace = قص المسافات
card-code = كود
filter-inline-remove = إزالة الفلتر
toast-clip-saved = تم تحديث النص
toast-preset-saved = تم حفظ الوصفة
toast-transform-empty = هذا التحويل لا ينطبق على هذا العنصر
toast-type-failed = تعذّرت كتابة النص في تلك النافذة.
toast-type-admin = ذلك البرنامج يعمل كمسؤول، لذا لا يستطيع التطبيق الكتابة فيه.
