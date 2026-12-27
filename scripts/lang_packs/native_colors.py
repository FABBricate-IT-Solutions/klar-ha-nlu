"""Native color words for non-Latin packs (package 4.4 / L-15).

English color keys are fine as the *canonical* second tuple element. Script packs
must not speak bare English. A Latin locale keeps an English spelling when that
spelling is the locale word and no native alternative is listed.
"""

from __future__ import annotations

EN_COLOR_WORDS = frozenset(
    {
        "red",
        "blue",
        "green",
        "yellow",
        "orange",
        "pink",
        "black",
        "white",
        "purple",
        "brown",
        "cyan",
        "magenta",
        "gray",
        "grey",
    }
)

# code -> [(spoken, canon), ...]
NATIVE: dict[str, list[tuple[str, str]]] = {
    "ar": [
        ("احمر", "red"),
        ("ازرق", "blue"),
        ("اخضر", "green"),
        ("اصفر", "yellow"),
        ("برتقالي", "orange"),
        ("وردي", "pink"),
        ("اسود", "black"),
        ("ابيض", "white"),
        ("بنفسجي", "purple"),
    ],
    "he": [
        ("אדום", "red"),
        ("כחול", "blue"),
        ("ירוק", "green"),
        ("צהוב", "yellow"),
        ("כתום", "orange"),
        ("ורוד", "pink"),
        ("שחור", "black"),
        ("לבן", "white"),
        ("סגול", "purple"),
    ],
    "fa": [
        ("قرمز", "red"),
        ("آبی", "blue"),
        ("سبز", "green"),
        ("زرد", "yellow"),
        ("نارنجی", "orange"),
        ("صورتی", "pink"),
        ("سیاه", "black"),
        ("سفید", "white"),
        ("بنفش", "purple"),
    ],
    "ur": [
        ("سرخ", "red"),
        ("نیلا", "blue"),
        ("سبز", "green"),
        ("پیلا", "yellow"),
        ("نارنجی", "orange"),
        ("گلابی", "pink"),
        ("کالا", "black"),
        ("سفید", "white"),
        ("جامنی", "purple"),
    ],
    "bg": [
        ("червен", "red"),
        ("син", "blue"),
        ("зелен", "green"),
        ("жълт", "yellow"),
        ("оранжев", "orange"),
        ("розов", "pink"),
        ("черен", "black"),
        ("бял", "white"),
        ("лилав", "purple"),
    ],
    "el": [
        ("κοκκινο", "red"),
        ("μπλε", "blue"),
        ("πρασινο", "green"),
        ("κιτρινο", "yellow"),
        ("πορτοκαλι", "orange"),
        ("ροζ", "pink"),
        ("μαυρο", "black"),
        ("ασπρο", "white"),
        ("μοβ", "purple"),
    ],
    "sr": [
        ("црвена", "red"),
        ("плава", "blue"),
        ("зелена", "green"),
        ("жута", "yellow"),
        ("наранџаста", "orange"),
        ("ружичаста", "pink"),
        ("црна", "black"),
        ("бела", "white"),
        ("љубичаста", "purple"),
    ],
    "uk": [
        ("червоний", "red"),
        ("синій", "blue"),
        ("зелений", "green"),
        ("жовтий", "yellow"),
        ("помаранчевий", "orange"),
        ("рожевий", "pink"),
        ("чорний", "black"),
        ("білий", "white"),
        ("фіолетовий", "purple"),
    ],
    "bn": [
        ("লাল", "red"),
        ("নীল", "blue"),
        ("সবুজ", "green"),
        ("হলুদ", "yellow"),
        ("কমলা", "orange"),
        ("গোলাপি", "pink"),
        ("কালো", "black"),
        ("সাদা", "white"),
        ("বেগুনি", "purple"),
    ],
    "gu": [
        ("લાલ", "red"),
        ("વાદળી", "blue"),
        ("લીલો", "green"),
        ("પીળો", "yellow"),
        ("નારંગી", "orange"),
        ("ગુલાબી", "pink"),
        ("કાળો", "black"),
        ("સફેદ", "white"),
        ("જાંબલી", "purple"),
    ],
    "kn": [
        ("ಕೆಂಪು", "red"),
        ("ನೀಲಿ", "blue"),
        ("ಹಸಿರು", "green"),
        ("ಹಳದಿ", "yellow"),
        ("ಕಿತ್ತಳೆ", "orange"),
        ("ಗುಲಾಬಿ", "pink"),
        ("ಕಪ್ಪು", "black"),
        ("ಬಿಳಿ", "white"),
        ("ನೇರಳೆ", "purple"),
    ],
    "ml": [
        ("ചുവപ്പ്", "red"),
        ("നീല", "blue"),
        ("പച്ച", "green"),
        ("മഞ്ഞ", "yellow"),
        ("ഓറഞ്ച്", "orange"),
        ("പിങ്ക്", "pink"),
        ("കറുപ്പ്", "black"),
        ("വെള്ള", "white"),
        ("പർപ്പിൾ", "purple"),
    ],
    "mr": [
        ("लाल", "red"),
        ("निळा", "blue"),
        ("हिरवा", "green"),
        ("पिवळा", "yellow"),
        ("नारिंगी", "orange"),
        ("गुलाबी", "pink"),
        ("काळा", "black"),
        ("पांढरा", "white"),
        ("जांभळा", "purple"),
    ],
    "ta": [
        ("சிவப்பு", "red"),
        ("நீலம்", "blue"),
        ("பச்சை", "green"),
        ("மஞ்சள்", "yellow"),
        ("ஆரஞ்சு", "orange"),
        ("இளஞ்சிவப்பு", "pink"),
        ("கருப்பு", "black"),
        ("வெள்ளை", "white"),
        ("ஊதா", "purple"),
    ],
    "te": [
        ("ఎరుపు", "red"),
        ("నీలం", "blue"),
        ("ఆకుపచ్చ", "green"),
        ("పసుపు", "yellow"),
        ("నారింజ", "orange"),
        ("గులాబీ", "pink"),
        ("నలుపు", "black"),
        ("తెలుపు", "white"),
        ("ఊదా", "purple"),
    ],
    "pa": [
        ("ਲਾਲ", "red"),
        ("ਨੀਲਾ", "blue"),
        ("ਹਰਾ", "green"),
        ("ਪੀਲਾ", "yellow"),
        ("ਸੰਤਰੀ", "orange"),
        ("ਗੁਲਾਬੀ", "pink"),
        ("ਕਾਲਾ", "black"),
        ("ਚਿੱਟਾ", "white"),
        ("ਬੈਂਗਣੀ", "purple"),
    ],
    "ne": [
        ("रातो", "red"),
        ("नीलो", "blue"),
        ("हरियो", "green"),
        ("पहेंलो", "yellow"),
        ("सुन्तला", "orange"),
        ("गुलाबी", "pink"),
        ("कालो", "black"),
        ("सेतो", "white"),
        ("बैजनी", "purple"),
    ],
    "hy": [
        ("կարմիր", "red"),
        ("կապույտ", "blue"),
        ("կանաչ", "green"),
        ("դեղին", "yellow"),
        ("նարնջագույն", "orange"),
        ("վարդագույն", "pink"),
        ("սև", "black"),
        ("սպիտակ", "white"),
        ("մանուշակագույն", "purple"),
    ],
    "ka": [
        ("წითელი", "red"),
        ("ლურჯი", "blue"),
        ("მწვანე", "green"),
        ("ყვითელი", "yellow"),
        ("ნარინჯისფერი", "orange"),
        ("ვარდისფერი", "pink"),
        ("შავი", "black"),
        ("თეთრი", "white"),
        ("იასამნისფერი", "purple"),
    ],
    "mn": [
        ("улаан", "red"),
        ("хөх", "blue"),
        ("ногоон", "green"),
        ("шар", "yellow"),
        ("улбаршар", "orange"),
        ("ягаан", "pink"),
        ("хар", "black"),
        ("цагаан", "white"),
        ("нилягаан", "purple"),
    ],
}


def drop_english_spoken(colors: list[tuple[str, str]]) -> list[tuple[str, str]]:
    """Drop an English spelling only when the lexicon already has a native word.

    French, Danish, and Swedish say "orange", and Danish also says "pink". Those
    are the locale words, not leftover English keys.
    """
    native_canons = {canon for word, canon in colors if word.casefold() not in EN_COLOR_WORDS}
    kept: list[tuple[str, str]] = []
    for word, canon in colors:
        if word.casefold() in EN_COLOR_WORDS and canon in native_canons:
            continue
        kept.append((word, canon))
    return kept


def colors_for(code: str, existing: list[tuple[str, str]] | None) -> list[tuple[str, str]] | None:
    """Prefer an explicit native table; otherwise strip English spoken keys."""
    if code in NATIVE:
        return list(NATIVE[code])
    if not existing:
        return None
    cleaned = drop_english_spoken(existing)
    return cleaned or None
