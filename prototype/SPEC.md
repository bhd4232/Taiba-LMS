# Loco prototype — স্পেসিফিকেশন

সিদ্ধান্ত (২০২৬-১২-২৪): prototype হবে **Loco (Rust) 1.4** দিয়ে। ডেভেলপমেন্টে SQLite, প্রোডাকশনে PostgreSQL।

## ১. কী প্রমাণ করতে হবে

| # | অংশ | "হয়েছে" ধরব যখন |
|---|-----|------------------|
| 1 | লগইন ও role | Admin ও Editor আলাদা অনুমতি পায়; অনুমতি সার্ভারে যাচাই হয়, শুধু মেনু লুকিয়ে নয় |
| 2 | দুই সাইট, এক অ্যাডমিন | একটি কোর্স এক বা দুই সাইটে প্রকাশ করা যায়; ডোমেইন অনুযায়ী সঠিক সাইট দেখায় |
| 3 | কোর্স ফর্ম | tab (AR/EN) ও repeater (মডিউল যোগ, মোছা, সাজানো) কাজ করে |
| 4 | পাবলিক কোর্স পাতা | আরবি RTL, Cairo ফন্ট, `#F56C08`; অ্যাডমিন থেকে ডিজাইন বদলানোর কোনো ব্যবস্থা নেই |

## ২. ডাটা মডেল

| টেবিল | মূল কলাম |
|-------|----------|
| `sites` | key, name_ar, name_en, domain, theme |
| `users` | email, password hash, name (Loco-র auth থেকে) |
| `site_users` | user_id, site_id, role (`admin`, `editor`) |
| `training_fields` | key, name_ar, name_en |
| `courses` | field_id, duration_hours, duration_days, delivery_modes, source_url |
| `course_translations` | course_id, locale, title, slug, intro, objectives |
| `course_modules` | course_id, position |
| `module_translations` | module_id, locale, title, description |
| `course_sites` | course_id, site_id, published |

কলামগুলো বর্তমান ACF ফিল্ড (`tcourse_intro`, `tcourse_duration_hours`, `tcourse_duration_days`, `tcourse_location_mode`, `tcourse_objectives`, `tcourse_modules`, `tcourse_source_url`) থেকে নেওয়া, যাতে ৯৫ কোর্স পরে ইম্পোর্ট করা যায়।

## ৩. Prototype-এর বাইরে

দিপ্লোমা ও সেমিস্টার, পেমেন্ট, কুইজ, সনদ, শিক্ষার্থী ড্যাশবোর্ড।

## ৪. জানা ঝুঁকি

- Loco-তে Filament-এর মতো তৈরি অ্যাডমিন প্যানেল নেই। scaffold দিয়ে সাধারণ CRUD পাওয়া যায়; repeater ও ট্যাব হাতে বানাতে হবে। এটাই prototype-এর সবচেয়ে বড় পরীক্ষা।
- Rust রক্ষণাবেক্ষণ করতে পারে এমন ডেভেলপার পাওয়া PHP-র চেয়ে কঠিন।
