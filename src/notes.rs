//! Scraps of paper people left behind.
use crate::city::Rng;
use crate::details::Faction;
use Faction::*;

pub struct Note {
    who: Option<Faction>,
    pub title: &'static str,
    pub body: &'static str,
}
const fn n(who: Option<Faction>, title: &'static str, body: &'static str) -> Note {
    Note { who, title, body }
}
pub const NOTES: &[Note] = &[
    n(None, "STÍLABÓK ÚR SKÓLA", "Dagur 3. Pabbi segir að flauturnar hafi bara verið æfing. Hann setti samt dýnurnar fyrir gluggann.\n\nDagur 6. Snjórinn er grár. Við megum ekki smakka hann. Ég smakkaði hann.\n\nDagur 11. Hárið á mér er að detta af og pabbi segir að það sé bara kuldinn."),
    n(None, "MIÐI UNDIR STEINI", "Jón,\n\nVið biðum í níu daga. Ég tók börnin og bílinn hennar mömmu þinnar og fer eins langt og hann kemst. Ef það er lokað í Mosfellsbæ göngum við.\n\nLykillinn er þar sem lykillinn er alltaf.\n\nR."),
    n(None, "VAKTAPLAN SPÍTALANS, BAKHLIÐ", "Joðið kláraðist á þriðjudag. Morfínið á miðvikudag. Læknarnir á föstudag.\n\nÞeim sem líður betur á þriðja degi batnar ekki. Ekki segja þeim það. Látið þau fá rúmin við gluggann."),
    n(None, "TILKYNNING ALMANNAVARNA NR. 14", "HALDIÐ YKKUR INNANDYRA. DREKKIÐ EKKI ÚR OPNUM VATNSBÓLUM.\n\nVarðskipið TÝR sækir eftirlifendur í gömlu höfnina á hádegi þann 4.\n\n(handskrifað) Það kom ekki. Við stóðum þarna fram í myrkur. Fjögur hundruð manns, og allir svo kurteisir yfir þessu."),
    n(None, "INNKAUPALISTI", "Kerti\nRafhlöður x2\nMjólk\nGóði lakkrísinn\n\n(annar penni, mörgum árum síðar) Ég fann þetta í úlpunni minni. Ég les það á hverju kvöldi. Enginn hefur sagt „góði lakkrísinn“ í ellefu ár."),
    n(None, "TALNING GRAFARANS", "Búið að grafa 61. Eftir 40 hætti ég að spyrja um nöfn, eftir 50 hætti ég að smíða krossa. Jörðin er volg á stöðum þar sem hún á ekkert með að vera volg.\n\nEinhver verður að taka mína. Skóflan er góð skófla."),
    n(None, "MINNISBÓK HERMANNS", "Þeir létu okkur sex fá tjald og strik á korti. Enginn fer suður yfir, enginn fer norður yfir. Enginn sagði okkur til hvers strikið væri.\n\nHleypti konu með barnavagn í gegn klukkan þrjú um nótt. Svo öllum. Svo fór ég og settist niður."),
    n(None, "LOFTSKEYTADAGBÓK", "02:10 Suð.\n02:40 Suð.\n03:15 Maður les upp fótboltaúrslit, á dönsku.\n03:16 Suð.\n\nÞetta er síðasta röddin sem heyrðist á nokkurri tíðni. Ég hef haft kveikt á tækinu í nítján ár."),
    n(None, "AFTAN Á KASSAKVITTUN", "Þeir koma inn þegar það er hljótt, ekki þegar það er dimmt. Hafið eitthvað tifandi. Klukku, krana, hvað sem er.\n\nVið hættum að trekkja okkar til að spara fjöðrina."),
    n(Some(Tollmen), "BÓKHALD TOLLARANNA", "Einn maður, enginn varningur: snúið við.\nTvær konur, súpa: súpan tekin, konunum hleypt í gegn.\nFólk af Hæðinni, x4, vopnað: veifað í gegn.\nMaður sem sagðist vera borgarstjórinn: hann var það. Rukkaður tvöfalt.\n\nForinginn segir okkur að telja alla. Foringinn segir ekki til hvers."),
    n(Some(Tollmen), "FYRIRMÆLI, NEGLD Á STAUR", "1. Enginn skýtur án þess að spyrja fyrst.\n2. Allir spyrja áður en þeir borða.\n3. Enginn fer suður fyrir Tjörn, ekki fyrir dósir, ekki upp á veðmál.\n4. Ef vélmennin í Hörpu byrja AFTUR að syngja, látið þau í friði. Haukur."),
    n(Some(Tollmen), "ÓKLÁRAÐ BRÉF", "Sigrún,\n\nÞú myndir ekki þekkja mig í dag. Ég var hjá þér í þriðja bekk. Þú gafst mér átta fyrir ljóð um hval.\n\nÉg innheimti tolla. Mig langar að hætta því. Er pláss á Hæðinni fyrir"),
    n(Some(Ember), "KVER GLÓÐARINNAR", "Hvað er undir borginni?\nYlur.\nHver kveikti hann?\nEnginn kveikti hann. Hann beið þess að verða afhjúpaður.\nHví brennum vér?\nVér brennum ekki. Vér þiðnum."),
    n(Some(Ember), "LJÓS SKRIFT Á SVÖRTU SPJALDI", "Fyrsta árið var það einn tónn. Nú er það hljómur.\n\nÉg hef talið smellina og skrifað þá niður, og þegar blöðin eru lögð hlið við hlið eru þau öll sama blaðið."),
    n(Some(Ember), "RIFIN BLAÐSÍÐA", "Bróðir Ari gekk niður á botn á vetrarsólstöðum. Við heyrðum hann hlæja fram á morgun. Þegar hann kom upp var hann mjög hávaxinn, og hann þekkti ekki orðið „hurð“."),
    n(Some(Hill), "TAFLA Í MATJURTAGARÐI", "BEÐ 1: rófur, hægar\nBEÐ 2: kartöflur, bara tvö augu. Ef augun eru þrjú, brennið\nBEÐ 3: grænkál. Grænkáli er sama um heimsendi\n\nÞú sem ert alltaf að færa garðdverginn: hættu því. Það er ekkert fyndið þegar hann snýr að glugganum mínum."),
    n(Some(Hill), "FEST Á HURÐ", "REGLUR HÆÐARINNAR\n\nAllir borða. Allir grafa. Enginn fer að skoða holuna.\n\nEf þið heyrið í orgelinu á nóttunni er það Bjarki. Ef þið heyrið í því og Bjarki er við hliðina á ykkur, vekið Sigrúnu."),
    n(Some(Shore), "DAGBÓK SKIPSTJÓRA", "Þorskur: 14. Ýsa: 6. Eitt með hendur: sleppt.\n\nLjósin komu fyrir nesið klukkan 04:00, eins og allar nætur. Þau hægja á sér þegar þau fara fram hjá okkur. Ég er farin að skilja eitt af okkar eftir kveikt. Annað væri dónaskapur."),
    n(Some(Shore), "MERKI Á NETI", "EIGN GRANDABÁTANNA\n\nTaktu fisk ef þig vantar mat. Skildu eftir bolta ef þú átt hann til. Ef þú skerð á þetta net mun ég þekkja þig á hnútunum þínum."),
];

/// Usually something written by whoever holds these streets.
pub fn pick(who: Option<Faction>, r: &mut Rng) -> usize {
    let own: Vec<usize> = (0..NOTES.len()).filter(|&i| NOTES[i].who == who).collect();
    let any: Vec<usize> = (0..NOTES.len()).filter(|&i| NOTES[i].who.is_none()).collect();
    let theirs = who.is_some() && r.chance(0.6);
    *r.pick(if theirs { &own } else { &any })
}
