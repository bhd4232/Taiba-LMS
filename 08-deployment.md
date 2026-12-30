# সার্ভারে তোলার নির্দেশিকা (কাজ ২২)

## যা ক্লায়েন্ট/আপনার কাছ থেকে লাগবে (এখন আটকে আছে)

| জিনিস | কেন |
|---|---|
| Linux সার্ভার (Ubuntu 24.04, ২ GB RAM যথেষ্ট) | অ্যাপ চালাতে |
| দুই সাইটের ডোমেইন ও DNS অ্যাক্সেস | HTTPS ও সাইট চেনার জন্য |
| SMTP অ্যাকাউন্ট | ইমেইল পাঠাতে (পাসওয়ার্ড রিসেট ইত্যাদি)। এখনো ইমেইল পাঠানো চালু করা হয়নি |
| ব্যাকআপ রাখার আলাদা জায়গা | এক ডিস্কের ব্যাকআপ যথেষ্ট নয় |

## ধাপ

### ১. সার্ভার প্রস্তুত

```sh
sudo apt update && sudo apt install -y postgresql caddy build-essential pkg-config
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
sudo useradd --system --home /srv/taiba-lms --shell /usr/sbin/nologin taiba
sudo mkdir -p /srv/taiba-lms/uploads /srv/taiba-backups
sudo chown taiba:taiba /srv/taiba-lms/uploads /srv/taiba-backups
```

### ২. ডাটাবেস

```sh
sudo -u postgres createuser --pwprompt taiba
sudo -u postgres createdb --owner taiba taiba_lms
```

### ৩. বিল্ড ও কপি

সার্ভারে সোর্স কোড রেখে:

```sh
cargo build --release
sudo cp target/release/taiba_lms-cli /srv/taiba-lms/
sudo cp -r assets config deploy /srv/taiba-lms/
```

### ৪. গোপন মান

`deploy/env.example` কপি করে `/etc/taiba-lms.env` বানান, মান বসান।

```sh
sudo cp deploy/env.example /etc/taiba-lms.env
sudo chown root:taiba /etc/taiba-lms.env && sudo chmod 640 /etc/taiba-lms.env
```

### ৫. সার্ভিস ও HTTPS

```sh
sudo cp deploy/taiba-lms.service /etc/systemd/system/
sudo systemctl daemon-reload && sudo systemctl enable --now taiba-lms
sudo cp deploy/Caddyfile /etc/caddy/Caddyfile   # আগে ডোমেইন দুটো বসান
sudo systemctl reload caddy
```

প্রথমবার চালু হলে ডাটাবেসের টেবিল নিজে থেকে তৈরি হয়।

### ৬. দুই সাইট ও প্রথম অ্যাডমিন

`/srv/taiba-lms` থেকে, env ফাইল লোড করে:

```sh
./taiba_lms-cli task site:create key:main name_ar:"<আরবি নাম>" name_en:"<English name>" domain:<domain> theme:taiba
./taiba_lms-cli task site:create key:second name_ar:"<আরবি নাম>" name_en:"<English name>" domain:<domain> theme:second
./taiba_lms-cli task user:create email:<email> name:"<name>" password:"<১২+ অক্ষর>" site:main role:admin
./taiba_lms-cli task user:create ...   # second সাইটের অ্যাডমিন হলে site:second
```

কমান্ড হিস্ট্রিতে পাসওয়ার্ড থেকে যায়। তৈরির পর `history -c` দিন।

### ৭. ব্যাকআপ

```sh
sudo chmod +x /srv/taiba-lms/deploy/backup.sh
sudo crontab -u taiba -e   # যোগ করুন: 30 2 * * * /srv/taiba-lms/deploy/backup.sh
```

ফেরত আনা: `pg_restore --clean --if-exists --dbname=<DATABASE_URL> db-YYYY-MM-DD.dump`, তারপর `uploads-*.tar.gz` খুলে `/srv/taiba-lms`-এ রাখুন। **চালুর আগে একবার ফেরত এনে পরীক্ষা করুন।**

## এখনো পরীক্ষা হয়নি

- PostgreSQL-এ অ্যাপ চালানো হয়নি (এই পিসিতে PostgreSQL নেই)। কোডে ডাটাবেস-নির্দিষ্ট SQL নেই, তবু প্রথম সার্ভারে সব পাতা যাচাই করতে হবে।
- ডেটা SQLite থেকে সরানো হয় না। সার্ভারে `courses:import`, `diplomas:import` টাস্ক চালিয়ে কোর্স আনতে হবে; পাতার লেখা ও ছবি প্যানেল থেকে দিতে হবে।
- Linux সার্ভারে বিল্ড ও সার্ভিস ফাইল।
