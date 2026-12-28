"""Spoken calendar lines the way a person would say them."""

from __future__ import annotations

from datetime import date, datetime, timedelta
from typing import Any
from zoneinfo import ZoneInfo

# item, created, deleted, moved, empty, today, tomorrow, all_day, at, clock
Row = tuple[str, str, str, str, str, str, str, str, str, str]

SAY: dict[str, Row] = {
    "de": ("{when} steht {summary} an.", "{summary} ist für {when} eingetragen.", "{summary} ist gelöscht.", "{summary} ist jetzt {when}.", "In nächster Zeit steht nichts an.", "heute", "morgen", "den ganzen Tag", "um {time}", "de"),
    "de-CH": ("{when} het's {summary}.", "{summary} isch für {when} ytrait.", "{summary} isch glöscht.", "{summary} isch jetzt {when}.", "S het nüüt astehends.", "hüt", "morn", "de ganz Tag", "um {time}", "de"),
    "de-AT": ("{when} steht {summary} an.", "{summary} ist für {when} eingetragen.", "{summary} ist gelöscht.", "{summary} ist jetzt {when}.", "In nächster Zeit steht nichts an.", "heute", "morgen", "den ganzen Tag", "um {time}", "de"),
    "en": ("{summary} is {when}.", "I added {summary} for {when}.", "{summary} is gone.", "{summary} is now {when}.", "Nothing coming up.", "today", "tomorrow", "all day", "at {time}", "12"),
    "en-GB": ("{summary} is {when}.", "I have put {summary} on for {when}.", "{summary} is gone.", "{summary} is now {when}.", "Nothing coming up.", "today", "tomorrow", "all day", "at {time}", "12"),
    "fr": ("{summary} est prévu {when}.", "J'ai noté {summary} pour {when}.", "{summary} est supprimé.", "{summary} est maintenant {when}.", "Rien de prévu.", "aujourd'hui", "demain", "toute la journée", "à {time}", "fr"),
    "nl": ("{when} staat {summary}.", "{summary} staat voor {when}.", "{summary} is verwijderd.", "{summary} is nu {when}.", "Er staat niets gepland.", "vandaag", "morgen", "de hele dag", "om {time}", "nl"),
    "es": ("Tienes {summary} {when}.", "He apuntado {summary} para {when}.", "He borrado {summary}.", "{summary} es ahora {when}.", "No hay nada próximo.", "hoy", "mañana", "todo el día", "a las {time}", "es"),
    "it": ("Hai {summary} {when}.", "Ho messo {summary} per {when}.", "Ho cancellato {summary}.", "{summary} è ora {when}.", "Non c'è nulla in programma.", "oggi", "domani", "tutto il giorno", "alle {time}", "it"),
    "pt": ("Tens {summary} {when}.", "Marquei {summary} para {when}.", "Apaguei {summary}.", "{summary} é agora {when}.", "Não há nada a seguir.", "hoje", "amanhã", "o dia todo", "às {time}", "pt"),
    "pt-BR": ("Você tem {summary} {when}.", "Marquei {summary} para {when}.", "Apaguei {summary}.", "{summary} agora é {when}.", "Nada pela frente.", "hoje", "amanhã", "o dia todo", "às {time}", "pt"),
    "ca": ("Tens {summary} {when}.", "He apuntat {summary} per {when}.", "He esborrat {summary}.", "{summary} ara és {when}.", "No hi ha res previst.", "avui", "demà", "tot el dia", "a les {time}", "es"),
    "ro": ("Ai {summary} {when}.", "Am notat {summary} pentru {when}.", "Am șters {summary}.", "{summary} este acum {when}.", "Nu e nimic programat.", "astăzi", "mâine", "toată ziua", "la {time}", "24"),
    "da": ("{summary} står {when}.", "Jeg har sat {summary} til {when}.", "{summary} er slettet.", "{summary} er nu {when}.", "Der står ikke noget.", "i dag", "i morgen", "hele dagen", "kl. {time}", "nord"),
    "nb": ("{summary} står {when}.", "Jeg har satt opp {summary} {when}.", "{summary} er slettet.", "{summary} er nå {when}.", "Ingenting kommer.", "i dag", "i morgen", "hele dagen", "kl. {time}", "nord"),
    "sv": ("{summary} är {when}.", "Jag har lagt in {summary} {when}.", "{summary} är borttagen.", "{summary} är nu {when}.", "Inget på gång.", "i dag", "i morgon", "hela dagen", "kl. {time}", "nord"),
    "fi": ("{summary} on {when}.", "Lisäsin kohteen {summary} ajalle {when}.", "{summary} on poistettu.", "{summary} on nyt {when}.", "Ei tulevia tapahtumia.", "tänään", "huomenna", "koko päivän", "klo {time}", "24"),
    "af": ("{summary} is {when}.", "Ek het {summary} geskeduleer vir {when}.", "{summary} is verwyder.", "{summary} is nou {when}.", "Niks kom aan nie.", "vandag", "môre", "die hele dag", "om {time}", "nl"),
    "cs": ("{summary} je {when}.", "Přidal jsem {summary} na {when}.", "{summary} je smazáno.", "{summary} je teď {when}.", "Nic se nechystá.", "dnes", "zítra", "celý den", "v {time}", "24"),
    "sk": ("{summary} je {when}.", "Pridal som {summary} na {when}.", "{summary} je zmazané.", "{summary} je teraz {when}.", "Nič sa nechystá.", "dnes", "zajtra", "celý deň", "o {time}", "24"),
    "pl": ("{summary} jest {when}.", "Wpisałem {summary} na {when}.", "Usunąłem {summary}.", "{summary} jest teraz {when}.", "Nic się nie szykuje.", "dzisiaj", "jutro", "przez cały dzień", "o {time}", "24"),
    "hu": ("{summary} {when} van.", "Felvettem: {summary}, {when}.", "{summary} törölve.", "{summary} most {when} van.", "Nincs közelgő esemény.", "ma", "holnap", "egész nap", "{time}-kor", "24"),
    "hr": ("{summary} je {when}.", "Dodao sam {summary} za {when}.", "{summary} je obrisano.", "{summary} je sada {when}.", "Nema predstojećih termina.", "danas", "sutra", "cijeli dan", "u {time}", "24"),
    "sl": ("{summary} je {when}.", "Dodat sem {summary} za {when}.", "{summary} je izbrisano.", "{summary} je zdaj {when}.", "Ni prihajajočih dogodkov.", "danes", "jutri", "cel dan", "ob {time}", "24"),
    "bg": ("{summary} е {when}.", "Добавих {summary} за {when}.", "{summary} е изтрито.", "{summary} вече е {when}.", "Няма предстоящи събития.", "днес", "утре", "целия ден", "в {time}", "24"),
    "el": ("{summary} είναι {when}.", "Έβαλα {summary} για {when}.", "Διέγραψα το {summary}.", "{summary} είναι πλέον {when}.", "Δεν υπάρχει κάτι προσεχές.", "σήμερα", "αύριο", "όλη μέρα", "στις {time}", "24"),
    "sr": ("{summary} је {when}.", "Додао сам {summary} за {when}.", "{summary} је обрисано.", "{summary} је сада {when}.", "Нема предстојећих догађаја.", "данас", "сутра", "цео дан", "у {time}", "24"),
    "sr-Latn": ("{summary} je {when}.", "Dodao sam {summary} za {when}.", "{summary} je obrisano.", "{summary} je sada {when}.", "Nema predstojećih događaja.", "danas", "sutra", "ceo dan", "u {time}", "24"),
    "uk": ("{summary} — {when}.", "Я додав {summary} на {when}.", "{summary} видалено.", "{summary} тепер {when}.", "Найближчим часом нічого немає.", "сьогодні", "завтра", "весь день", "о {time}", "24"),
    "zh-CN": ("{when}有{summary}。", "已把{summary}记在{when}。", "已删掉{summary}。", "{summary}改到{when}了。", "最近没有安排。", "今天", "明天", "全天", "{time}", "zh"),
    "zh-TW": ("{when}有{summary}。", "已把{summary}記在{when}。", "已刪掉{summary}。", "{summary}改到{when}了。", "最近沒有行程。", "今天", "明天", "整天", "{time}", "zh"),
    "zh-HK": ("{when}有{summary}。", "已經將{summary}記喺{when}。", "刪咗{summary}。", "{summary}改到{when}。", "近期冇行程。", "今日", "聽日", "全日", "{time}", "zh"),
    "ar": ("لديك {summary} {when}.", "أضفت {summary} في {when}.", "حذفت {summary}.", "{summary} أصبح {when}.", "لا يوجد شيء قريب.", "اليوم", "غدًا", "طوال اليوم", "الساعة {time}", "24"),
    "he": ("יש {summary} {when}.", "הוספתי את {summary} ל{when}.", "מחקתי את {summary}.", "{summary} עכשיו {when}.", "אין כלום בקרוב.", "היום", "מחר", "כל היום", "בשעה {time}", "24"),
    "fa": ("{summary} {when} است.", "{summary} را برای {when} گذاشتم.", "{summary} حذف شد.", "{summary} الان {when} است.", "چیزی در پیش نیست.", "امروز", "فردا", "تمام روز", "ساعت {time}", "24"),
    "ur": ("{when} {summary} ہے۔", "میں نے {summary} {when} لکھ دیا۔", "{summary} حذف ہو گیا۔", "{summary} اب {when} ہے۔", "قریب کچھ نہیں۔", "آج", "کل", "پورے دن", "{time} بجے", "24"),
    "tr": ("{when} {summary} var.", "{summary} etkinliğini {when} ekledim.", "{summary} silindi.", "{summary} artık {when}.", "Yakında bir şey yok.", "bugün", "yarın", "tüm gün", "saat {time}", "24"),
    "th": ("มี{summary}{when}", "ใส่{summary}ไว้{when}แล้ว", "ลบ{summary}แล้ว", "{summary}ย้ายเป็น{when}", "ไม่มีนัดใกล้ ๆ นี้", "วันนี้", "พรุ่งนี้", "ทั้งวัน", "เวลา {time}", "th"),
    "ko": ("{when} {summary} 있어요.", "{summary}을 {when}에 넣었어요.", "{summary} 지웠어요.", "{summary}은 이제 {when}이에요.", "곧 있을 일정이 없어요.", "오늘", "내일", "하루 종일", "{time}", "ko"),
    "ja": ("{when}、{summary}があります。", "{summary}を{when}に入れました。", "{summary}を消しました。", "{summary}は{when}になりました。", "この先の予定はありません。", "今日", "明日", "終日", "{time}", "ja"),
    "cy": ("Mae {summary} {when}.", "Rydw i wedi rhoi {summary} ar gyfer {when}.", "Mae {summary} wedi'i dileu.", "Mae {summary} nawr {when}.", "Dim byd ar y gweill.", "heddiw", "yfory", "drwy'r dydd", "am {time}", "24"),
    "et": ("{summary} on {when}.", "Lisasin {summary} ajale {when}.", "{summary} on kustutatud.", "{summary} on nüüd {when}.", "Midagi ees ei ole.", "täna", "homme", "kogu päev", "kell {time}", "24"),
    "eu": ("{summary} daukazu {when}.", "{summary} jarri dut {when}.", "{summary} ezabatu dut.", "{summary} orain {when} da.", "Ez dago ezer hurbil.", "gaur", "bihar", "egun osoan", "{time}etan", "24"),
    "ga": ("Tá {summary} {when}.", "Chuir mé {summary} síos do {when}.", "Scrios mé {summary}.", "Tá {summary} {when} anois.", "Níl aon rud ag teacht.", "inniu", "amárach", "an lá ar fad", "ag {time}", "24"),
    "gl": ("Tes {summary} {when}.", "Anotei {summary} para {when}.", "Borrei {summary}.", "{summary} agora é {when}.", "Non hai nada próximo.", "hoxe", "mañá", "todo o día", "ás {time}", "es"),
    "is": ("{summary} er {when}.", "Ég setti {summary} á {when}.", "{summary} er eytt.", "{summary} er nú {when}.", "Ekkert á döfinni.", "í dag", "á morgun", "allan daginn", "klukkan {time}", "nord"),
    "lb": ("{when} steet {summary}.", "{summary} ass fir {when} agedroen.", "{summary} ass geläscht.", "{summary} ass elo {when}.", "Näischt steet un.", "haut", "muer", "de ganzen Dag", "um {time}", "de"),
    "kw": ("Yma {summary} {when}.", "My a worras {summary} rag {when}.", "{summary} yw diles.", "{summary} yw {when} lemmyn.", "Nyns eus travyth a-dheu.", "hedhyw", "avorow", "dres an jydh", "dhe {time}", "24"),
    "lt": ("{summary} yra {when}.", "Įrašiau {summary} {when}.", "{summary} ištrinta.", "{summary} dabar {when}.", "Nieko artimiausiu metu nėra.", "šiandien", "rytoj", "visą dieną", "{time}", "24"),
    "lv": ("{summary} ir {when}.", "Ieliku {summary} uz {when}.", "{summary} ir dzēsts.", "{summary} tagad ir {when}.", "Tuvākajā laikā nekā nav.", "šodien", "rīt", "visu dienu", "plkst. {time}", "24"),
    "id": ("{summary} ada {when}.", "Saya masukkan {summary} untuk {when}.", "{summary} sudah dihapus.", "{summary} sekarang {when}.", "Tidak ada yang segera.", "hari ini", "besok", "sehari penuh", "pukul {time}", "24"),
    "ms": ("{summary} ada {when}.", "Saya letak {summary} untuk {when}.", "{summary} sudah dipadam.", "{summary} sekarang {when}.", "Tiada apa-apa terdekat.", "hari ini", "esok", "sehari penuh", "pukul {time}", "24"),
    "sw": ("{summary} iko {when}.", "Nimeweka {summary} kwa {when}.", "{summary} imefutwa.", "{summary} sasa ni {when}.", "Hakuna kinachokuja.", "leo", "kesho", "siku nzima", "saa {time}", "24"),
    "vi": ("Bạn có {summary} {when}.", "Tôi đã ghi {summary} vào {when}.", "Đã xóa {summary}.", "{summary} giờ là {when}.", "Không có gì sắp tới.", "hôm nay", "ngày mai", "cả ngày", "lúc {time}", "24"),
    "hi": ("{when} {summary} है।", "मैंने {summary} {when} लिख दिया।", "{summary} हटा दिया।", "{summary} अब {when} है।", "आगे कुछ नहीं है।", "आज", "कल", "पूरे दिन", "{time} बजे", "24"),
    "bn": ("{when} {summary} আছে।", "আমি {summary} {when} লিখেছি।", "{summary} মুছেছি।", "{summary} এখন {when}।", "কাছাকাছি কিছু নেই।", "আজ", "কাল", "সারাদিন", "{time}টায়", "24"),
    "gu": ("{when} {summary} છે.", "મેં {summary} {when} લખ્યું.", "{summary} કાઢી નાખ્યું.", "{summary} હવે {when} છે.", "નજીકમાં કંઈ નથી.", "આજે", "કાલે", "આખો દિવસ", "{time} વાગ્યે", "24"),
    "kn": ("{when} {summary} ಇದೆ.", "ನಾನು {summary} {when} ಹಾಕಿದೆ.", "{summary} ತೆಗೆದಿದೆ.", "{summary} ಈಗ {when}.", "ಮುಂದೆ ಏನು ಇಲ್ಲ.", "ಇಂದು", "ನಾಳೆ", "ಇದೀ ದಿನ", "{time}kke", "24"),
    "ml": ("{when} {summary} ഉണ്ട്.", "ഞാന് {summary} {when} ചേർത്തു.", "{summary} മാറ്റി.", "{summary} ഇപ്പോൾ {when}.", "അടുത്ത് ഒന്നുമില്ല.", "ഇന്നു", "നാളെ", "ദിവസം മുഴുവന്", "{time}nu", "24"),
    "mr": ("{when} {summary} आहे.", "मी {summary} {when} लिहिले.", "{summary} काढले.", "{summary} आता {when} आहे.", "पुढे काही नाही.", "आज", "उद्या", "दिवसभर", "{time} vajta", "24"),
    "ta": ("{when} {summary} உள்ளது.", "நான் {summary} {when} போட்டேன்.", "{summary} நீக்கப்பட்டது.", "{summary} இப்போது {when}.", "அருகில் ஒன்றுமில்லை.", "இன்று", "நாளை", "நாள் முழுவதும்", "{time}kku", "24"),
    "te": ("{when} {summary} ఉంది.", "నేను {summary} {when} పెట్టాను.", "{summary} తీసాను.", "{summary} ఇప్పుడు {when}.", "ముందు ఏమి లేదు.", "ఈరోజు", "రేపు", "రోజంతా", "{time}ki", "24"),
    "pa": ("{when} {summary} ਹੈ.", "ਮੈਂ {summary} {when} ਲਿਖਿਆ.", "{summary} ਹਟਾ ਦਿੱਤਾ.", "{summary} ਹੁਣ {when} ਹੈ.", "ਨੇੜੇ ਕੁਝ ਨਹੀ.", "ਅੱਜ", "ਕੱਲ", "ਸਾਰਾ ਦਿਨ", "{time} vaje", "24"),
    "ne": ("{when} {summary} छ.", "मैले {summary} {when} लेखे.", "{summary} हटायो.", "{summary} अब {when} हो.", "नजिक केही छैन.", "आज", "भोली", "दिनभरी", "{time} baje", "24"),
    "hy": ("{summary} {when} է.", "Ես գրանտեցի {summary} {when}.", "{summary} ջնջվեց.", "{summary} հիմա {when} է.", "Մոտ ոչինչ չկա.", "այսօր", "վաղչ", "ամբողջոր օրը", "{time}-in", "24"),
    "ka": ("{summary} არის {when}.", "ჩავწერე {summary} {when}.", "{summary} წაიშალა.", "{summary} ახლა {when} არის.", "ახლო არაფერი არის.", "დღეს", "ხვალ", "მთელი დღე", "{time}-ze", "24"),
    "mn": ("{when} {summary} байна.", "Би {summary}-г {when} нэмсэн.", "{summary} устгасан.", "{summary} одоо {when}.", "Ойрын үед юу ч алга.", "өнөөдөр", "маргааш", "өдөржин", "{time} цагт", "24"),
}

_KEYS = ("calendar_item", "calendar_created", "calendar_deleted", "calendar_moved", "calendar_empty", "calendar_today", "calendar_tomorrow", "calendar_all_day", "calendar_at")


def templates(pack: str) -> dict[str, str]:
    row = SAY.get(pack) or SAY.get("en")
    out = {key: row[index] for index, key in enumerate(_KEYS)}
    out["calendar_clock"] = row[9]
    return out


def fill(pack: str, key: str, **slots: str) -> str:
    template = templates(pack).get(key) or ""
    for name, value in slots.items():
        template = template.replace(f"{{{name}}}", value)
    return template.strip()


def _zone(hass: Any) -> ZoneInfo:
    name = str(getattr(getattr(hass, "config", None), "time_zone", None) or "UTC")
    try:
        return ZoneInfo(name)
    except Exception:  # noqa: BLE001
        return ZoneInfo("UTC")


def _as_start(event: dict[str, Any]) -> datetime | date | None:
    raw = event.get("start") or event.get("start_date_time") or event.get("start_date")
    if isinstance(raw, dict):
        raw = raw.get("dateTime") or raw.get("date")
    if isinstance(raw, (datetime, date)):
        return raw
    text = str(raw or "").strip()
    if not text:
        return None
    # Python 3.11+ accepts a date-only string in datetime.fromisoformat and returns
    # midnight. That made all-day events speak "12 AM" instead of "all day" (#508).
    if "T" not in text and " " not in text:
        try:
            return date.fromisoformat(text[:10])
        except ValueError:
            return None
    try:
        return datetime.fromisoformat(text.replace("Z", "+00:00"))
    except ValueError:
        try:
            return date.fromisoformat(text[:10])
        except ValueError:
            return None


def is_all_day(event: dict[str, Any], start: datetime | date | None) -> bool:
    """True only for date-only starts — never for a timed datetime (H-07)."""
    raw = event.get("start")
    if isinstance(raw, datetime):
        return False
    if isinstance(raw, dict) and raw.get("date") and not raw.get("dateTime"):
        return True
    if isinstance(start, datetime):
        return False
    if isinstance(start, date):
        return True
    stamp = str(raw or "")
    if "T" in stamp or " " in stamp:
        return False
    return len(stamp) >= 8


_WEEKDAYS: dict[str, tuple[str, ...]] = {
    "de": ("Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"),
    "en": ("Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"),
    "fr": ("lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"),
}


def _weekday_name(day: date, pack: str) -> str:
    names = _WEEKDAYS.get(pack) or _WEEKDAYS.get(pack.split("-")[0]) or _WEEKDAYS["en"]
    return names[day.weekday()]


def _local_day(start: datetime | date, hass: Any) -> date:
    zone = _zone(hass)
    if isinstance(start, datetime):
        stamp = start if start.tzinfo is not None else start.replace(tzinfo=zone)
        return stamp.astimezone(zone).date()
    return start


def clock(when: datetime, pack: str) -> str:
    kind = templates(pack)["calendar_clock"]
    hour24 = when.hour
    minute = when.minute
    if kind == "12":
        hour = when.strftime("%I").lstrip("0") or "12"
        suffix = when.strftime("%p").lstrip()
        return f"{hour} {suffix}" if minute == 0 else f"{hour}:{when:%M} {suffix}"
    if kind == "de":
        return f"{hour24} Uhr" if minute == 0 else f"{hour24}:{when:%M} Uhr"
    if kind == "nl":
        return f"{hour24} uur" if minute == 0 else f"{hour24}:{when:%M}"
    if kind == "nord":
        return f"{hour24}" if minute == 0 else f"{hour24}:{when:%M}"
    if kind == "fr":
        return f"{hour24} heures" if minute == 0 else f"{hour24} h {when:%M}"
    if kind in {"es", "it", "pt"}:
        return f"{hour24}" if minute == 0 else f"{hour24}:{when:%M}"
    if kind == "ja":
        return f"{hour24}時" if minute == 0 else f"{hour24}時{minute}分"
    if kind == "zh":
        return f"{hour24}点" if minute == 0 else f"{hour24}点{minute}分"
    if kind == "ko":
        return f"{hour24}시" if minute == 0 else f"{hour24}시 {minute}분"
    if kind == "th":
        return f"{hour24} น." if minute == 0 else f"{hour24}:{when:%M} น."
    return f"{hour24}:{when:%M}"


def when_label(start: datetime | date, all_day: bool, pack: str, hass: Any) -> str:
    zone = _zone(hass)
    today = datetime.now(zone).date()
    day = _local_day(start, hass)
    if day == today:
        day_word = fill(pack, "calendar_today")
    elif day == today + timedelta(days=1):
        day_word = fill(pack, "calendar_tomorrow")
    else:
        # Spoken weekday, not an ISO date (H-07).
        day_word = _weekday_name(day, pack)
    if all_day:
        whole = fill(pack, "calendar_all_day")
        if pack.startswith("zh") or pack in {"ja", "th"}:
            return f"{day_word}{whole}"
        return f"{day_word} {whole}".strip()
    stamp = start if isinstance(start, datetime) else datetime.combine(start, datetime.min.time(), tzinfo=zone)
    if stamp.tzinfo is None:
        stamp = stamp.replace(tzinfo=zone)
    else:
        stamp = stamp.astimezone(zone)
    at = fill(pack, "calendar_at", time=clock(stamp, pack))
    return f"{day_word} {at}".strip()


def when_from_bounds(start: datetime, all_day: bool, pack: str, hass: Any) -> str:
    return when_label(start, all_day, pack, hass)
