"""Turns the client's diploma text into diplomas.json for `diplomas:import`.

Usage: python extract_diplomas.py ../../diplomas_content.txt diplomas.json
"""

import json
import re
import sys

UNACCREDITED = "لم يتم اعتماد"

ARABIC_HEADINGS = {
    "معلومات عن البرنامج": "overview",
    "الفئة المستهدفة": "audience",
    "أهمية التخصص": "importance",
    "فرص العمل": "careers",
    "فرص العمل بعد التخرج": "careers",
    "القطاعات ذات الصلة": "sectors",
    "مزايا البرنامج والقيم المضافة": "advantages",
    "الخطة العلمية": "plan",
    "الخطة التدريبية": "plan",
}

ENGLISH_HEADINGS = {
    "Program Overview": "overview",
    "Target Audience": "audience",
    "Importance of the Specialization": "importance",
    "Career Opportunities": "careers",
    "Related Sectors": "sectors",
    "Program Advantages and Added Value": "advantages",
    "Academic Plan": "plan",
}

NUMBER = re.compile(r"^\s*\d+\s*[.)]\s*")


def clean(text):
    return re.sub(r"[ \t]+", " ", text).strip()


def title_of(line):
    """The name without its number and accreditation note."""
    name = NUMBER.sub("", line)
    name = re.sub(r"\(.*?\)", "", name)
    return clean(name)


def details(lines, headings):
    """One dict per diploma: its title line and the text under each heading."""
    first = next(key for key, value in headings.items() if value == "overview")
    starts = [i for i, line in enumerate(lines) if clean(line) == first]
    found = []
    for position, start in enumerate(starts):
        end = starts[position + 1] - 1 if position + 1 < len(starts) else len(lines)
        item = {"title": title_of(lines[start - 1])}
        section = None
        for line in lines[start:end]:
            text = clean(line)
            if text.startswith("---TABLE---") or text == "Diploma Card Information":
                break
            if text in headings:
                section = headings[text]
                item[section] = []
            elif text and section:
                item[section].append(text)
        found.append(
            {key: "\n".join(value) if isinstance(value, list) else value for key, value in item.items()}
        )
    return found


def summaries(lines):
    """The short list: numbered title, one paragraph, then a picture idea."""
    found = []
    for i, line in enumerate(lines[:-1]):
        if NUMBER.match(line) and clean(lines[i + 1]) and i + 2 < len(lines):
            following = clean(lines[i + 2])
            if following.startswith(("الصورة المقترحة", "Suggested Image")):
                found.append(
                    {
                        "title": title_of(line),
                        "summary": clean(lines[i + 1]),
                        "accredited": UNACCREDITED not in line,
                    }
                )
    return found


def main(source, target):
    with open(source, encoding="utf-8-sig") as handle:
        lines = [line.rstrip("\n") for line in handle]

    english_start = next(i for i, line in enumerate(lines) if NUMBER.sub("", line).startswith("Diploma in"))
    arabic, english = lines[:english_start], lines[english_start:]

    arabic_cards, arabic_details = summaries(arabic), details(arabic, ARABIC_HEADINGS)
    english_cards, english_details = summaries(english), details(english, ENGLISH_HEADINGS)
    counts = [len(x) for x in (arabic_cards, arabic_details, english_cards, english_details)]
    if counts != [14, 14, 14, 14]:
        sys.exit(f"expected 14 of each, found {counts}")

    fields = ["overview", "audience", "importance", "careers", "sectors", "advantages", "plan"]
    diplomas = []
    for card_ar, full_ar, card_en, full_en in zip(arabic_cards, arabic_details, english_cards, english_details):
        record = {"accredited": card_ar["accredited"]}
        for locale, card, full in (("ar", card_ar, full_ar), ("en", card_en, full_en)):
            record[locale] = {"title": card["title"], "summary": card["summary"]}
            for name in fields:
                record[locale][name] = full.get(name, "")
        diplomas.append(record)

    with open(target, "w", encoding="utf-8", newline="\n") as handle:
        json.dump(diplomas, handle, ensure_ascii=False, indent=2)
    missing = [
        (d[locale]["title"], name)
        for d in diplomas
        for locale in ("ar", "en")
        for name in fields
        if not d[locale][name]
    ]
    print(f"{len(diplomas)} diplomas written, {sum(not d['accredited'] for d in diplomas)} not yet accredited")
    for title, name in missing:
        print(f"missing {name}: {title}")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
