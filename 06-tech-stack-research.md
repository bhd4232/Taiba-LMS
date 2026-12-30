# ০৬ — টেক স্ট্যাক রিসার্চ: Rust, Go নাকি PHP; দুই সাইট এক ব্যাকএন্ডে

রিসার্চের তারিখ: ২০২৬-১২-২৩। এই ফাইলের তথ্য সময়ের সাথে দ্রুত বদলাবে, বিশেষ করে Laravel Go/Rust।

> **সিদ্ধান্ত (২০২৬-১২-২৪):** নিচের সুপারিশের বদলে Loco (Rust) বেছে নেওয়া হয়েছে। [prototype/SPEC.md](prototype/SPEC.md) দেখুন।

## ১. নতুন চাহিদা

- দুটি সাইট, একটি ব্যাকএন্ড থেকে পরিচালনা।
- ক্লায়েন্ট ডিজাইন, লেআউট ও স্ট্রাকচার বদলাতে পারবেন না, তবে সেগুলো তাঁর পছন্দ হতে হবে।
- কন্টেন্ট ACF-এর মতো ফিল্ড দিয়ে চলবে।
- নিরাপত্তার জন্য Rust বা Go-তে আগ্রহ।

## ২. সুপারিশ

1. **কাস্টম অ্যাপ।** দুই সাইট, কেন্দ্রীয় ব্যাকএন্ড আর লক করা ডিজাইনের চাহিদায় [01](01-decisions-and-architecture.md)-এর আগের সুপারিশ (WordPress) বদলাচ্ছে।
2. **ভাষা: এখন Laravel (PHP 8.6) + Filament 5।** Rust বা Go এখন নয়।
3. **Go-তে যাওয়ার ইচ্ছা থাকলে:** ডিজাইন ও ডাটা মডেল আগে করা হবে (এগুলো ভাষার ওপর নির্ভর করে না)। Laravel Go stable হলে কোড শুরুর আগে আবার সিদ্ধান্ত। Rust আর Go-র মধ্যে বাছতে হলে Go; এই প্রজেক্টে Rust-এর বাড়তি গতি লাগবে না, আর শেখা ও রক্ষণাবেক্ষণ কঠিন।

**এর মূল্য:** কাস্টম অ্যাপে Tutor LMS-এর মতো তৈরি LMS নেই। কোর্স প্লেয়ার, কুইজ, সনদ, পেমেন্ট সব বানাতে হবে, তাই সময় [03](03-step-by-step-plan.md)-এর আন্দাজের চেয়ে বেশি লাগবে। ডিজাইনের যেকোনো বদলে ডেভেলপার লাগবে।

**সবচেয়ে সস্তা বিকল্প:** WordPress Multisite। এক জায়গা থেকে দুই সাইট চলে, আগের কাজ প্রায় পুরোটা থাকে। তবে PHP ও প্লাগইন-নির্ভরতা থেকে যায়।

## ৩. Laravel Rust ও Laravel Go-র অবস্থা

- ঘোষণা: Rust ২০২৬-১২-০১, Go ২০২৬-১২-০২।
- দুটোই **beta**। অফিসিয়াল ডক বলছে, 1.0-র আগের রিলিজে breaking change থাকতে পারে।
- Rust-এর stable সম্পর্কে অফিসিয়াল ব্লগ: ছয় থেকে আট সপ্তাহ ফিডব্যাকের পর (অর্থাৎ আনুমানিক জানুয়ারি ২০২৭-এর মাঝ থেকে শেষ)।
- Go-র stable তারিখ অফিসিয়াল পাতায় নেই। একটি সেকেন্ডারি সূত্র ৪ জানুয়ারি বলেছে; নিশ্চিত করা যায়নি।
- আছে: authentication, authorization, ORM/migration, queue, mail, file storage, localization। ফ্রন্টএন্ডে Inertia (React/Vue/Svelte)। কম্পাইল হয়ে একটি binary হয়।
- উল্লেখ নেই: অ্যাডমিন প্যানেল, পেমেন্ট/billing, multi-tenancy, Arabic/RTL। এগুলো নিজে বানাতে হতে পারে।
- Laravel বলছে PHP সংস্করণ পুরোপুরি মেইনটেইন ও সাপোর্ট করা হবে।

অন্যান্য: **Goravel** (Laravel Go থেকে আলাদা কমিউনিটি প্রজেক্ট, 1.18, জুলাই ২০২৬) এবং **Loco** (Rust, Rails-ধাঁচের, 1.0 জুলাই ২০২৬)। সীমিত সার্চে এদের জন্য Filament-মানের অ্যাডমিন প্যানেল পাইনি।

## ৪. নিরাপত্তা ও "PHP পিছিয়ে পড়ছে"

- PHP পরিত্যক্ত নয়। 8.6 বেরিয়েছে নভেম্বর ২০২৬-এ, নিরাপত্তা সাপোর্ট ২০৩০-এর শেষ পর্যন্ত।
- WordPress-এর ঝুঁকি প্রধানত প্লাগইনে। Patchstack-এর ২০২৫ সালের ডাটায় নতুন দুর্বলতার ৯১% প্লাগইনে, ৯% থিমে, core-এ মাত্র ৬টি। কাস্টম অ্যাপে এই প্লাগইন-ঝুঁকি থাকে না, ভাষা যা-ই হোক।
- PHP runtime-এও সম্প্রতি দুটি critical RCE (CVE-2026-109618, CVE-2026-109619) প্যাচ হয়েছে। তাই runtime আপডেট রাখা বাধ্যতামূলক।
- Rust/Go memory-সংক্রান্ত এক শ্রেণির ত্রুটি কমায়। কিন্তু ভুল অনুমতি, ভুল কনফিগারেশন, পুরনো dependency বা ফাঁস হওয়া পাসওয়ার্ড ভাষা ঠেকায় না।
- ক্লায়েন্ট ডিজাইন বদলাতে না পারা আসে কাস্টম কোড-আর্কিটেকচার থেকে, ভাষা থেকে নয়।

## ৫. তুলনা

| | WordPress Multisite | Laravel PHP + Filament | Laravel Go | Laravel Rust |
|---|---|---|---|---|
| অবস্থা | পরিণত | পরিণত | beta | beta |
| অ্যাডমিন প্যানেল | wp-admin | Filament, তৈরি | নিজে বানাতে হবে | নিজে বানাতে হবে |
| LMS ফিচার | প্লাগইন | নিজে বানাতে হবে | নিজে বানাতে হবে | নিজে বানাতে হবে |
| আগের কাজ পুনর্ব্যবহার | প্রায় সব | কন্টেন্ট ও ফিল্ড-কাঠামো | কন্টেন্ট ও ফিল্ড-কাঠামো | কন্টেন্ট ও ফিল্ড-কাঠামো |
| ডিজাইন লক | role দিয়ে সীমিত | কোডে, সম্পূর্ণ | কোডে, সম্পূর্ণ | কোডে, সম্পূর্ণ |
| রক্ষণাবেক্ষণ | সহজ | সহজ থেকে মাঝারি | মাঝারি | কঠিন |

**Arabic/RTL:** Filament 5-এ আরবি অনুবাদ ও RTL আছে, তবে একটি থার্ড-পার্টি সূত্র বলছে অনুবাদ অসম্পূর্ণ ও RTL আংশিক। শুরুতেই পরীক্ষা করতে হবে।

## ৬. প্রস্তাবিত আর্কিটেকচার

- একটি অ্যাপ, একটি ডাটাবেস, একটি অ্যাডমিন।
- `sites` টেবিল। প্রতিটি কন্টেন্ট কোন সাইটের তা চিহ্নিত; একটি কোর্স দুই সাইটেই দেখানো যাবে।
- প্রতিটি সাইটের নিজস্ব ডোমেইন ও থিম। থিম git-এ কোড হিসেবে থাকে; অ্যাডমিন থেকে বদলানোর কোনো ব্যবস্থাই থাকে না।
- ডিজাইন আগে, অনুমোদন পরে কোড: ক্লায়েন্টের প্রধান প্রতিটি পাতার ডিজাইনে লিখিত সম্মতি দেবেন।
- অ্যাকাউন্ট ও role সাইটভিত্তিক।
- সার্ভার, ডোমেইন, কোড repository ও ব্যাকআপ প্রধানের মালিকানায় ([05](05-owner-proof-system.md) সেকশন ৮)।

**ACF-এর মতো ফিল্ড:** ফিল্ডের সংজ্ঞা কোডে থাকবে (migration + Filament ফর্ম)। ক্লায়েন্ট মান বদলাতে পারবেন, কাঠামো নয়।

| ACF | নতুন অ্যাডমিন |
|-----|---------------|
| Tab | Tabs |
| Text, Textarea | TextInput, Textarea |
| Repeater (সেমিস্টার → বিষয়) | Repeater + আলাদা টেবিল |
| Image | FileUpload |
| Post Object | relationship Select |
| WPML অনুবাদ | AR/EN translatable ফিল্ড |

## ৭. আগের কাজের কী হবে

| আগের কাজ | নতুন সিস্টেমে |
|----------|---------------|
| ৯৫ কোর্স (AR/EN), ১৪ দিপ্লোমা, সেমিস্টার ডাটা | ইম্পোর্ট করা যাবে |
| ACF ফিল্ড গ্রুপ | ডাটাবেস কাঠামো ও অ্যাডমিন ফর্ম |
| HTML রেফারেন্স ডিজাইন | টেমপ্লেট হিসেবে কোড হবে |
| Elementor টেমপ্লেট | সরাসরি আসবে না, নতুন করে কোড |
| WPCode শর্টকোড | অ্যাপ্লিকেশন কোড |

EduBlink থিমের সোর্স ফাইল প্রজেক্ট ফোল্ডারে নেই। আছে HTML রেফারেন্স, Elementor JSON ও ACF JSON।

## ৮. বাকি প্রশ্ন

- **দ্বিতীয় সাইট কোনটি?** অনুমান `taibainstitute.com.sa`। বাইরে থেকে দেখে মনে হয় সেটি WordPress + WPLMS থিম, আর `courses.taibainstitute.com.sa` নামে আলাদা ট্রেনিং প্ল্যাটফর্ম আছে। সেখানে শিক্ষার্থী ও কোর্সের ডাটা থাকতে পারে, যা মাইগ্রেট করতে হতে পারে।
- স্ট্যাক ঠিক হলে [03](03-step-by-step-plan.md)-এর phase ও সময়ের আন্দাজ নতুন করে লিখতে হবে; বর্তমানটি WordPress-ভিত্তিক।

## সূত্র

- [Introducing Laravel Rust](https://laravel.com/blog/introducing-laravel-for-rust)
- [Introducing Laravel Go](https://laravel.com/blog/introducing-laravel-for-go)
- [Laravel Rust and Cloud announcement](https://laravel.com/blog/laravel-rust-and-laravel-cloud-for-every-framework)
- [Laravel Rust docs](https://laravel.com/rust/docs), [Laravel Go docs](https://laravel.com/go/docs)
- [daily.dev: Laravel Go enters beta](https://daily.dev/posts/laravel-go-enters-beta-a-full-stack-go-framework-alongside-laravel-rust-ikcv54lmt)
- [Goravel release notes](https://www.goravel.dev/prologue/releases.html)
- [Loco](https://github.com/loco-rs/loco)
- [Filament tenancy docs](https://filamentphp.com/docs/5.x/users/tenancy)
- [PHP supported versions](https://www.php.net/supported-versions.php), [endoflife.date: PHP](https://endoflife.date/php), [PHP news 2026](https://www.php.net/archive/2026.php)
- [Patchstack: State of WordPress Security 2026](https://patchstack.com/whitepaper/state-of-wordpress-security-in-2026/)
