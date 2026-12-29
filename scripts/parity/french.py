"""French surface form for the parity sentences: accents, articles, prepositions, agreement.

`sentences.py` joins bare lexemes (`eteins tout lumiere salon`). Nobody says that, so for French
each clause is parsed back into verb, noun, room and value and written the way it is spoken
(`éteins toutes les lumières du salon`). A word this module does not know raises, so a new
lexeme cannot slip into the dataset unspoken.
"""

from __future__ import annotations

# Compact room token -> (gender, spoken name). Gender picks du / de la / de l'.
ROOMS = {
    "salon": ("m", "salon"),
    "cuisine": ("f", "cuisine"),
    "salle": ("f", "salle à manger"),
    "salledebain": ("f", "salle de bain"),
    "bainmaster": ("f", "salle de bain parentale"),
    "chambre": ("f", "chambre"),
    "chambremaster": ("f", "chambre parentale"),
    "chambre2": ("f", "chambre 2"),
    "chambre3": ("f", "chambre 3"),
    "chambre4": ("f", "chambre 4"),
    "entree": ("f", "entrée"),
    "couloir": ("m", "couloir"),
    "garage": ("m", "garage"),
    "buanderie": ("f", "buanderie"),
    "toilettes": ("p", "toilettes"),
    "bureau": ("m", "bureau"),
    "famille": ("f", "salle familiale"),
}
# Compact noun -> (gender, singular, plural).
NOUNS = {
    "lumiere": ("f", "lumière", "lumières"),
    "lampe": ("f", "lampe", "lampes"),
    "plafond": ("m", "plafond", "plafonds"),
    "ilot": ("m", "îlot", "îlots"),
    "globe": ("m", "globe", "globes"),
    "store": ("m", "store", "stores"),
    "chauffage": ("m", "chauffage", "chauffages"),
    "ac": ("f", "clim", "clims"),
    "ventilateur": ("m", "ventilateur", "ventilateurs"),
    "interrupteur": ("m", "interrupteur", "interrupteurs"),
    "serrure": ("f", "serrure", "serrures"),
    "aspirateur": ("m", "aspirateur", "aspirateurs"),
    "tele": ("f", "télé", "télés"),
    "tv": ("f", "tv", "tv"),
    "pc": ("m", "pc", "pc"),
    "lavelinge": ("m", "lave-linge", "lave-linge"),
    "lavevaisselle": ("m", "lave-vaisselle", "lave-vaisselle"),
    "sechelinge": ("m", "sèche-linge", "sèche-linge"),
    "minuteur": ("m", "minuteur", "minuteurs"),
    "scene": ("f", "scène", "scènes"),
    "musique": ("f", "musique", "musiques"),
}
VERBS = {
    "allume": "allume",
    "eteins": "éteins",
    "mets": "mets",
    "ouvre": "ouvre",
    "ferme": "ferme",
    "verrouille": "verrouille",
    "deverrouille": "déverrouille",
}
# Lights that carry their own name in the test home.
NAMED_LIGHTS = {"ankleide": "lumière ankleide", "chevet": "lampe de chevet"}
SIDES = {"left": "gauche", "right": "droite"}
COLORS = {"rouge", "bleu", "vert", "jaune", "orange", "rose", "noir", "blanc", "violet"}
UNITS = {"minute": "minutes", "seconde": "secondes"}
# Fixed phrases, follow-up words and text that is not about a device.
WHOLE = {
    "sombre": "plus sombre",
    "moyen": "moyen",
    "blancchaud": "blanc chaud",
    "next": "suivant",
    "pause": "pause",
    "asdfghjkl qwerty": "asdfghjkl qwerty",
    "capital france": "quelle est la capitale de la France",
    "capitale france": "quelle est la capitale de la France",
    "quelle heure": "quelle heure est-il",
    "quel temps": "quel temps fait-il",
    "quel calendrier": "quels sont mes rendez-vous",
    "quel musique": "quelle musique passe",
    "moinsfort musique": "mets la musique moins fort",
    "quel wohn und esszimmer": "quel est l'état de wohn und esszimmer",
    "allume alloff": "active alloff",
}

# Cases whose oracle wants the room and not the lamp (only the "état" question keeps the
# room), or a reading instead of a device state.
CASES = {
    "m0_exact/representative::exact_state_persistence": [["quel est l'état de la lumière de l'entrée", "12"]],
    "conversation/climate::temperature_query": ["quelle est la température du salon"],
}


def starts_with_vowel(word: str) -> bool:
    return word[:1].lower() in "aeéèêiîoôuy"


def the(gender: str, word: str) -> str:
    if gender == "p":
        return f"les {word}"
    if starts_with_vowel(word):
        return f"l'{word}"
    return f"{'la' if gender == 'f' else 'le'} {word}"


def of(gender: str, word: str) -> str:
    if gender == "p":
        return f"des {word}"
    if gender == "m" and not starts_with_vowel(word):
        return f"du {word}"
    return f"de {the(gender, word)}"


def of_room(token: str) -> str:
    return of(*ROOMS[token])


class Clause:
    """One noun phrase read from compact tokens, plus whatever follows it."""

    def __init__(self, tokens: list[str]) -> None:
        rest = list(tokens)
        self.all = rest[:1] == ["tout"]
        if self.all:
            rest.pop(0)
        self.noun = rest.pop(0)
        self.gender, self.head = self._head(rest)
        self.room = rest.pop(0) if rest and rest[0] in ROOMS else None
        self.excluded: list[str] = []
        while rest[:1] == ["sauf"]:
            self.excluded.append(rest[1])
            del rest[:2]
        self.rest = rest

    def _head(self, rest: list[str]) -> tuple[str, str]:
        if self.noun == "chevet":
            return "f", f"{NAMED_LIGHTS['chevet']} {SIDES[rest.pop(0)]}"
        if self.noun in NAMED_LIGHTS:
            return "f", NAMED_LIGHTS[self.noun]
        if self.noun == "sensor":
            rest.pop(0)
            return "m", "capteur de porte"
        gender, one, many = NOUNS[self.noun]
        if self.noun in {"minuteur", "scene"} and rest:
            return gender, f"{one} {rest.pop(0)}"
        return gender, many if self.all else one

    @property
    def spoken(self) -> str:
        if self.all:
            text = f"{'toutes' if self.gender == 'f' else 'tous'} les {self.head}"
        else:
            text = the(self.gender, self.head)
        if self.room:
            text += f" {of_room(self.room)}"
        for token in self.excluded:
            gender, word = ROOMS[token] if token in ROOMS else NOUNS[token][:2]
            text += f" sauf {the(gender, word)}"
        return text

    @property
    def of_spoken(self) -> str:
        """`de` + the noun phrase, contracted where French contracts (`du store du salon`)."""
        if self.all:
            return f"de {self.spoken}"
        tail = f" {of_room(self.room)}" if self.room else ""
        return of(self.gender, self.head) + tail

    def value(self) -> str:
        if not self.rest:
            return ""
        first = self.rest[0]
        if first in COLORS:
            return f" en {first}"
        if self.rest[1:] == ["pourcent"]:
            return f" à {first} pour cent"
        if self.noun in {"chauffage", "ac"}:
            return f" à {first} degrés"
        return f" à {first} %"


def question(clause: Clause) -> str:
    e = "e" if clause.gender == "f" else ""
    s = "s" if clause.all else ""
    verb = "sont" if clause.all else "est"
    if clause.noun in {"lumiere", "lampe"}:
        return f"est-ce que {clause.spoken} {verb} allumé{e}{s}"
    if clause.noun == "store":
        return f"est-ce que {clause.spoken} {verb} ouvert{e}{s}"
    if clause.noun == "serrure":
        return f"est-ce que {clause.spoken} {verb} verrouillé{e}{s}"
    return f"quel est l'état {clause.of_spoken}"


def list_clause(verb: str, item: str, target: str) -> str:
    where = "liste" if target == "liste" else target
    if verb == "ajoute":
        return f"ajoute {item} à la {where}"
    return f"coche {item} sur la {where}"


def clause(text: str) -> str:
    if text in WHOLE:
        return WHOLE[text]
    tokens = text.split()
    if all(token.isdigit() for token in tokens):
        return text
    if len(tokens) == 1:
        return tokens[0] if tokens[0] in COLORS else the(*NOUNS[tokens[0]][:2])
    verb, rest = tokens[0], tokens[1:]
    if verb == "et":
        gender, word = ROOMS[rest[0]]
        return f"et {the(gender, word)} aussi"
    if verb == "globe":
        # "globe et plafond chambre eteins"
        return f"éteins le globe et {Clause(rest[1:-1]).spoken}"
    if verb in {"ajoute", "fait"}:
        return list_clause(verb, rest[0], rest[1])
    if verb == "joue" and rest[0] != "minuteur":
        what = "de la musique" if rest[0] == "musique" else rest[0]
        gender, word = ROOMS[rest[1]]
        return f"joue {what} dans {the(gender, word)}"
    noun = Clause(rest)
    if verb == "quel":
        return question(noun)
    if verb == "joue":
        return f"reprends {noun.spoken}"
    if verb == "pause":
        return f"mets {noun.spoken} en pause"
    if verb == "sombre":
        return f"baisse {noun.spoken}"
    if noun.noun == "minuteur" and noun.rest:
        return f"lance {noun.spoken} pour {noun.rest[0]} {UNITS[noun.rest[1]]}"
    return f"{VERBS[verb]} {noun.spoken}{noun.value()}"


def sentence(text: str) -> str:
    return " puis ".join(clause(part.strip()) for part in text.split(" puis "))


def natural(turns: str | list) -> str | list:
    """Spoken French for one sentence or for a nested list of turns."""
    if isinstance(turns, str):
        try:
            return sentence(turns)
        except (KeyError, IndexError) as error:
            raise ValueError(f"no spoken French for {turns!r}: {error}") from error
    return [natural(turn) for turn in turns]


def natural_overlay(overlay: dict[str, list]) -> dict[str, list]:
    return {label: CASES.get(label) or natural(turns) for label, turns in overlay.items()}


def room_aliases(rooms: dict[str, list[str]]) -> dict[str, list[str]]:
    """The spoken room names the sentences use, as the aliases a French household would set."""
    return {area: list(dict.fromkeys(ROOMS[name][1] if name in ROOMS else name for name in names)) for area, names in rooms.items()}
