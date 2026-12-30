# Taiba LMS প্রোটোটাইপ

Loco (Rust) দিয়ে বানানো। এক অ্যাডমিন প্যানেল থেকে দুই সাইটের কোর্স চলে। কী আছে আর কী নেই তা [../prototype/SPEC.md](../prototype/SPEC.md)-এ লেখা।

## চালানো

এই ফোল্ডার (`Taiba-LMS/taiba_lms`) থেকে:

ডেমো সাইট, অ্যাকাউন্ট ও তিনটি আসল কোর্স তৈরি করতে (একবার):

```powershell
cargo loco task demo:setup
```

সার্ভার চালু করতে:

```powershell
cargo loco start
```

| ঠিকানা | কী |
|---|---|
| http://localhost:5150/admin | অ্যাডমিন প্যানেল |
| http://taiba.localhost:5150 | প্রথম সাইট |
| http://second.localhost:5150 | দ্বিতীয় সাইট (নাম, domain ও রং এখনো placeholder) |

ডেমো অ্যাকাউন্টের ইমেইল ও পাসওয়ার্ড `src/tasks/demo_setup.rs`-এ আছে। `demo:setup` production-এ চলে না।

## সব কোর্স আমদানি

বর্তমান ওয়েবসাইটের ৯৫টি কোর্স `../seed-data/courses.json`-এ আছে। `demo:setup`-এর পরে:

```powershell
cargo loco task courses:import file:../seed-data/courses.json site:main
```

- যে কোর্স আগে থেকে আছে (একই রেজিস্ট্রেশন লিংক বা একই শিরোনাম), তাতে হাত দেওয়া হয় না। তাই আবার চালালে কিছু দ্বিগুণ হয় না।
- `site:main` দিলে নতুন কোর্সগুলো প্রথম সাইটে প্রকাশিত হয়। না দিলে খসড়া থাকে।
- কোনো একটি কোর্সে ভুল থাকলে কিছুই লেখা হয় না।

`courses.json` তৈরি হয় ওয়েবসাইটের আর্কাইভ (`training_courses_content.md`) থেকে। আবার বানাতে `Taiba-LMS/seed-data` ফোল্ডার থেকে:

```powershell
python extract_courses.py ../../training_courses_content.md courses.json
```

উৎস থেকে যা হুবহু আসেনি বা অসম্পূর্ণ, ক্লায়েন্টকে দেখে নিতে হবে:

- শুধু আরবি আমদানি হয়েছে। আর্কাইভে English নেই।
- ৭টি কোর্সে কোনো মডিউল নেই। "البرنامج التدريبي (اجتياز اختبار التحصيلي)"-এ উদ্দেশ্যও নেই, আর তার ভূমিকা আসলে ফোন নম্বরসহ একটি বিজ্ঞাপন।
- ৭টি কোর্সে ঘণ্টা আর ৮টিতে দিন দেওয়া নেই। "البرامج التأهيلية"-র মেয়াদ মাসে, তাই ভূমিকার প্রথম লাইনে লেখা আছে।
- ৬টি খুব লম্বা মডিউল-লাইনের শিরোনাম ছেঁটে "…" দেওয়া হয়েছে; পুরো লেখা বিবরণে আছে।
- "রেজিস্ট্রেশন লিংক" এখনো পুরোনো সাইটের কোর্স পাতায় যায়।

## আসল অ্যাকাউন্ট

পাবলিক sign-up নেই। অ্যাকাউন্ট বানাতে হয় কমান্ড দিয়ে:

```powershell
cargo loco task user:create email:a@example.com name:"Name" password:"<১২+ অক্ষর>" site:main role:admin
```

`role` হলো `admin` বা `editor`। Editor কোর্স লেখে ও সম্পাদনা করে। প্রকাশ ও মুছতে পারে শুধু admin।

পাসওয়ার্ড ভুলে গেলে বা বদলাতে হলে:

```powershell
cargo loco task user:password email:a@example.com password:"<১২+ অক্ষর>"
```

এতে ওই অ্যাকাউন্টের সব session শেষ হয় এবং login-এর আটকও খুলে যায়।

## Login সুরক্ষা

- একই ঠিকানা (IP) থেকে এক অ্যাকাউন্টে ১৫ মিনিটে ৫টি চেষ্টা, আর সব অ্যাকাউন্ট মিলিয়ে ২০টি। সফল login-এ ওই অ্যাকাউন্টের গোনা মুছে যায়।
- অনেক আলাদা ঠিকানা থেকে একই অ্যাকাউন্টে চেষ্টা করলে কোনো মোট সীমা নেই। থাকলে বাইরের কেউ আসল ব্যবহারকারীকে আটকে দিতে পারত। তাই পাসওয়ার্ড অন্তত ১২ অক্ষরের।
- Session সার্ভারে রাখা হয়। Logout করলে তা সত্যিই বাতিল হয়, আর ৮ ঘণ্টা নিষ্ক্রিয় থাকলে শেষ হয়।

## যাচাই

```powershell
cargo test
```

```powershell
cargo clippy --all-targets -- -D warnings
```

## Live-এ নেওয়ার আগে

- `config/production.yaml`-এর জন্য `SESSION_SECRET`, `DATABASE_URL`, `HOST` দিতে হবে।
- সার্ভারের সামনে reverse proxy (যেমন nginx) থাকলে `CLIENT_IP_SOURCE=RightmostXForwardedFor` দিতে হবে। না দিলে সবার IP একটাই দেখাবে, ফলে কয়েকজনের ভুলে সবার login আটকে যাবে।
- ইমেইলে পাসওয়ার্ড reset আর দুই-ধাপের login নেই। ইমেইল reset-এর জন্য SMTP লাগবে।
