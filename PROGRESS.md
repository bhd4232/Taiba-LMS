# কাজের অগ্রগতি

ব্যবহারকারীর নির্দেশ (২০২৬-১২-২৯): [07-page-by-page-tasks.md](07-page-by-page-tasks.md)-এর ৩২টি কাজ একটানা শেষ করতে হবে। থামা যাবে না। প্রতিটি কাজ শেষে ছবি (screenshot) পাঠিয়ে পরেরটা শুরু হবে। usage limit শেষ হলে নতুন limit-এ আবার শুরু হবে। ৩২টি শেষে জানাতে হবে।

## প্রতিটি কাজের নিয়ম

1. `taiba_lms/`-এ বানানো (পাবলিক পাতা আর admin ফর্ম একসাথে)।
2. `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings`, `cargo test`।
3. চালু server-এ browser দিয়ে দেখা (desktop ও mobile)।
4. screenshot `screenshots/NN-নাম.jpg` হিসেবে রেখে ব্যবহারকারীকে পাঠানো।
5. নিচের টেবিল হালনাগাদ, তারপর পরের কাজ।

যা ক্লায়েন্টের তথ্য বা বাইরের অ্যাকাউন্ট ছাড়া শেষ হয় না, তার যতটুকু সম্ভব বানিয়ে **আটকে আছে** লিখে কারণ দিতে হবে। লাইসেন্স নম্বর, ফি, আইনি লেখার মতো তথ্য বানিয়ে লেখা যাবে না।

## অবস্থা

| # | কাজ | অবস্থা | মন্তব্য |
|---|-----|--------|---------|
| ১ | Header, menu, footer, সাইট সেটিংস | শেষ | test ৩০টি ও clippy পাস; `screenshots/01-*.jpg`। ফোন, ঠিকানা, link নমুনা |
| ২ | ছবি আপলোড | শেষ | JPG/PNG/WebP, ৫ MB পর্যন্ত। `screenshots/02-images.jpg` |
| ৩ | দিপ্লোমা তালিকা | শেষ | ১৪টি দিপ্লোমা। `screenshots/03-*` |
| ৪ | দিপ্লোমা বিস্তারিত | শেষ | সেমিস্টারের লেখা নমুনা, আসল syllabus দরকার। `screenshots/04-*` |
| ৫ | কোর্স তালিকা ও বিস্তারিত | শেষ | ৯৬টি কোর্স। `screenshots/05-*` |
| ৬ | ভর্তি আবেদন ফর্ম | শেষ | `screenshots/06-*` |
| ৭ | Training Fields | শেষ | `screenshots/07-*` |
| ৮ | হোম | শেষ | `screenshots/08-*` |
| ৯ | About Us, Vision & Mission | শেষ | লেখা ক্লায়েন্টের PDF থেকে, বাকিটা নমুনা। `screenshots/09-*` |
| ১০ | CEO Message | শেষ | `screenshots/10-*` |
| ১১ | Licensing & Accreditation | আটকে আছে | পাতা তৈরি; আসল লাইসেন্স/অ্যাক্রেডিটেশন নম্বর দরকার। `screenshots/11-*` |
| ১২ | Admission | শেষ | নমুনা লেখা, ভর্তির শর্ত যাচাই দরকার। `screenshots/12-*` |
| ১৩ | Branches | শেষ | PDF-এ ৩ শাখা, CEO বার্তায় জেদ্দা/পূর্বাঞ্চলও আছে: ক্লায়েন্টকে জিজ্ঞেস করতে হবে। `screenshots/13-*` |
| ১৪ | Contact | শেষ | ফোন ও ঠিকানা যাচাই দরকার। `screenshots/14-*` |
| ১৫ | FAQ | শেষ | `screenshots/15-*` |
| ১৬ | আইনি পাতা | আটকে আছে | পাতা তৈরি; অনুমোদিত আইনি লেখা দরকার। `screenshots/16-*` |
| ১৭ | Media Center, User Guides | শেষ | আসল ফাইল/খবর দরকার। `screenshots/17-*` |
| ১৮ | ব্যবহারকারী ও role | শেষ | `screenshots/18-*` |
| ১৯ | Activity log ও trash | শেষ | `screenshots/19-*` |
| ২০ | Dashboard হোম | শেষ | `screenshots/20-*` |
| ২১ | English লেখা | আটকে আছে | English কাঠামো তৈরি; ৯৫টি কোর্সের English লেখা live সাইট থেকে আনতে অনুমতি দরকার। `screenshots/21-*` |
| ২২ | Server, domain, database, backup, ইমেইল | আটকে আছে | নির্দেশিকা `08-deployment.md`, ফাইল `taiba_lms/deploy/`, `site:create` টাস্ক, PostgreSQL ড্রাইভার। সার্ভার, ডোমেইন, SMTP দরকার; PostgreSQL-এ চালানো হয়নি |
| ২৩ | পুরোনো link redirect, SEO | শেষ | sitemap, robots, পুরোনো ৯৫টি কোর্স-লিংক redirect। চালুর দিন পুরোনো ডোমেইন নতুন সার্ভারে আনতে হবে। `screenshots/23-*` |
| ২৪ | পূর্ণ test, স্টাফ গাইড, launch | আটকে আছে | পূর্ণ test পাস (২১ unit + ৩৯ integration), clippy পরিষ্কার, প্যানেলে স্টাফ গাইড `/admin/help`। launch সার্ভার ও অনুমোদনের অপেক্ষায়। `screenshots/24-*` |
| ২৫ | Student registration ও login | শেষ | `/register`, `/login`, `/account`; তথ্য রাখার সম্মতি। ইমেইলে পাসওয়ার্ড reset নেই (SMTP দরকার), স্টাফ বদলে দেয়। `screenshots/25-*` |
| ২৬ | Student dashboard | শেষ | অগ্রগতি, অবস্থা, প্রোগ্রামে আবেদন। `screenshots/26-*` |
| ২৭ | Payment ও invoice | আটকে আছে | ভ্যাটসহ ইনভয়েস, হাতে বা ব্যাংকে পেমেন্ট; অনলাইন gateway অ্যাকাউন্ট ও VAT তথ্য দরকার। `screenshots/27-*` |
| ২৮ | Course player | শেষ | player তৈরি; আসল lesson ও video দরকার (এখন নমুনা)। `screenshots/28-*` |
| ২৯ | Quiz ও assignment | শেষ | quiz-এর নম্বর স্বয়ংক্রিয়, assignment প্রশিক্ষক দেখেন; আসল প্রশ্ন দরকার। `screenshots/29-*` |
| ৩০ | সনদ ও যাচাই | শেষ | সনদ ও `/verify`; সনদের নকশা ক্লায়েন্টের অনুমোদন দরকার। `screenshots/30*` |
| ৩১ | উপস্থিতি, গ্রেড, transcript | শেষ | উপস্থিতি %, গ্রেড, transcript। ন্যূনতম উপস্থিতি বা গ্রেড স্কেলের নিয়ম প্রয়োগ হয় না (নীতি দরকার)। `screenshots/31-*` |
| ৩২ | Instructor dashboard | শেষ | `/instructor`: উপস্থিতি ও নম্বর। `screenshots/32-*` |
