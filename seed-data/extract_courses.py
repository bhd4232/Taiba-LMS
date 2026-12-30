"""Turn the course archive of the current website into the import file.

Usage (from Taiba-LMS/seed-data):
    python extract_courses.py ../../training_courses_content.md courses.json

The script reports what it could not place. A source line that ends up nowhere
is an error: nothing is written.
"""

import json
import re
import sys

FIELDS = {
    "المجال المالي والإداري": "finance-admin",
    "المجال الهندسي": "engineering",
    "مجال الحاسب الي": "computing",
    "الاجتماعي وتطوير الذات": "social",
    "المجال القانوني": "legal",
    "السياحة والفندقة": "tourism",
    "المجال الاعلامي": "media",
    "البرامج التأهيلية": "qualifying",
}

TITLE_MAX = 200  # the same limit the application enforces
BULLET = re.compile(r"^[\s\-–—•§·.:،*]+")
NUMBER = re.compile(r"^\d{1,2}\s*[.)\-–](?=\s|$)\s*")  # "3." or "3- " of a list


def clean(line):
    line = line.replace("\xa0", " ")
    line = re.sub("[\u200b\u200e\u200f\ufeff]", "", line)
    return re.sub(r"\s+", " ", line).strip()


def unbullet(line):
    return NUMBER.sub("", BULLET.sub("", line).strip()).strip()


def same_text(a, b):
    return re.sub(r"\W", "", a) == re.sub(r"\W", "", b)


def is_heading(line):
    return line.endswith(":") or line.startswith(("المحور ", "الوحدة "))


def is_split_title(words):
    """A table heading of the old site arrives one word per line. Three or more
    words that all carry the article are a list of separate topics instead."""
    return (
        len(words) == 2
        or not words[0].startswith("ال")
        or any(not word.startswith("ال") for word in words[1:])
    )


def repair(lines):
    """Join what the old site's layout broke apart. A lone ":" ends the heading
    before it."""
    joined, run = [], []

    def flush():
        if len(run) > 1 and is_split_title(run):
            joined.append(" ".join(run))
        else:
            joined.extend(run)
        run.clear()

    for line in lines:
        if line == ":":
            flush()
            if not joined:
                continue
            tail = joined.pop()
            # "Introduction to producing" / "podcasts" / ":"
            if " " not in tail and joined and not joined[-1].endswith((".", ":", "،")):
                tail = f"{joined.pop()} {tail}"
            joined.append(tail.rstrip(":") + ":")
            continue
        text = unbullet(line)
        if not text:
            continue
        if " " in text:
            flush()
            joined.append(text)
        else:
            run.append(text)
    flush()
    return joined


def to_module(line):
    """One point of a flat list. A long "name: explanation" is split in two."""
    name, colon, rest = line.partition(":")
    if len(line) > 120 and colon and rest.strip() and len(name) <= 100:
        return {"title": name.strip(), "lines": [rest.strip()]}
    if len(line) > TITLE_MAX:
        short = line[:150].rsplit(" ", 1)[0]
        return {"title": short + "…", "lines": [line]}
    return {"title": line.rstrip(":").strip(), "lines": []}


def to_modules(outline):
    """Lines ending in ":" head a group. Without any, every line is a module."""
    # Or the list alternates between a short name and its explanation.
    names, texts = outline[0::2], outline[1::2]
    if (
        len(outline) >= 4
        and len(names) == len(texts)
        and all(len(name) <= 40 for name in names)
        and all(len(text) > max(70, 3 * len(name)) for name, text in zip(names, texts))
    ):
        return [{"title": n, "description": t} for n, t in zip(names, texts)]

    modules, group = [], None
    for line in outline:
        if is_heading(line):
            group = to_module(line)
            modules.append(group)
        elif group is None:
            modules.append(to_module(line))
        else:
            group["lines"].append(line)
    return [
        {"title": m["title"], "description": "\n".join(m["lines"])} for m in modules
    ]


def parse_course(title, raw_lines):
    url, hours, days, modes, duration_text = "", None, None, [], ""
    intro, objectives, outline, description = [], [], [], []
    state = "intro"

    for raw in raw_lines:
        line = clean(raw)
        if not re.search(r"\w", line):
            if state == "modules" and line == ":":
                outline.append(line)
            continue
        if line.startswith("**الرابط:**"):
            url = line.removeprefix("**الرابط:**").strip()
        elif re.match(r"سجل ال[أا]ن", line):
            continue
        elif state != "modules" and (m := re.fullmatch(r"(\d+) ?ساعة.*", line)):
            hours, state = int(m.group(1)), "facts"
        elif state != "modules" and (m := re.fullmatch(r"(\d+) ?عدد ال[أا]يام", line)):
            days = int(m.group(1))
        elif (
            state in ("intro", "facts")
            and len(line) < 40
            and ("اون لاين" in line or "مقر المعهد" in line)
        ):
            modes = [
                key
                for key, words in (("online", "اون لاين"), ("onsite", "مقر المعهد"))
                if words in line
            ]
        elif line.startswith("المدة الزمنية"):
            duration_text = line
        elif line == "وصف البرنامج":
            state = "description"
        elif line == "الأهداف العامة" and state != "modules":
            state = "objectives"
        elif state != "modules" and re.match(r"أهداف (دورة|الدورة)", line):
            state = "objectives"
        elif line == "محاور الدورة":
            state = "modules"
        elif state == "intro":
            if not same_text(line, title):
                intro.append(line)
        elif state == "description":
            description.append(line)
        elif state == "objectives":
            objectives.append(line)
        elif state == "modules":
            outline.append(line)
        else:
            raise ValueError(f"{title}: unplaced line after the facts: {line}")

    # The qualifying programmes give a description instead of an outline: a
    # bulleted one is a list of topics, plain paragraphs are the introduction.
    if description:
        if any(line.startswith(("§", "•")) for line in description):
            outline += description
        else:
            intro += description
    if duration_text:
        intro.insert(0, duration_text)

    topics = repair(outline)
    # "Below are the topics..." introduces the list; it is not a topic.
    intro += [t for t in topics if t.startswith("وفيما يلي")]
    topics = [t for t in topics if not t.startswith("وفيما يلي")]
    # A single long "...:" sentence above the whole list introduces it; it is
    # not the name of a module.
    headings = [t for t in topics if is_heading(t)]
    if len(headings) == 1 and topics[0] == headings[0] and len(headings[0]) > 40:
        intro.append(topics.pop(0))

    return {
        "title": clean(title),
        "source_url": url,
        "duration_hours": hours,
        "duration_days": days,
        "online": "online" in modes,
        "onsite": "onsite" in modes,
        "intro": "\n".join(intro),
        "objectives": "\n".join(filter(None, map(unbullet, objectives))),
        "modules": to_modules(topics),
    }, intro, objectives, outline


def lost_lines(course, intro, objectives, outline):
    """Lines that were collected but are in no field of the result."""
    kept = "\n".join(
        [course["intro"], course["objectives"]]
        + [f"{m['title']}\n{m['description']}" for m in course["modules"]]
    )
    kept = re.sub(r"\W", "", kept)
    return [
        line
        for line in intro + objectives + outline
        if re.sub(r"\W", "", unbullet(line)) not in kept
    ]


def main(source, target):
    text = open(source, encoding="utf-8").read()
    courses, lost = [], []
    for block in re.split(r"(?m)^## ", text)[1:]:
        heading = block.splitlines()[0].strip()
        chunks = re.split(r"(?m)^### ", block)[1:]
        if not chunks:
            continue
        key = FIELDS[heading]
        for chunk in chunks:
            title, *lines = chunk.splitlines()
            course, *parts = parse_course(title.strip(), [x for x in lines if x.strip() != "---"])
            courses.append({"field": key, **course})
            lost += [(title, line) for line in lost_lines(course, *parts)]

    def count(test):
        return sum(1 for c in courses if test(c))

    print("courses", len(courses))
    for key in FIELDS.values():
        print(f"  {key}: {count(lambda c: c['field'] == key)}")
    print("with hours", count(lambda c: c["duration_hours"] is not None))
    print("with days", count(lambda c: c["duration_days"] is not None))
    print("with a delivery mode", count(lambda c: c["online"] or c["onsite"]))
    for name in ("source_url", "intro", "objectives", "modules"):
        empty = [c["title"] for c in courses if not c[name]]
        print(f"without {name}: {len(empty)}", *empty, sep="\n    ")
    titles = [m["title"] for c in courses for m in c["modules"]]
    print("modules", len(titles), "longest title", max(map(len, titles)))
    print("shortened titles", sum(t.endswith("…") for t in titles))

    if lost:
        for title, line in lost:
            print("LOST", title, "|", line)
        sys.exit("some source lines were not placed; nothing written")

    with open(target, "w", encoding="utf-8", newline="\n") as handle:
        json.dump(courses, handle, ensure_ascii=False, indent=2)
        handle.write("\n")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
