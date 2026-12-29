//! Scraps of paper people left behind.
use crate::city::Rng;
use crate::details::Faction;
use Faction::*;

pub struct Note {
    who: Option<Faction>,
    /// The one building it lies in; empty for those found anywhere.
    pub place: &'static str,
    pub title: &'static str,
    pub body: &'static str,
}
const fn n(who: Option<Faction>, title: &'static str, body: &'static str) -> Note {
    Note { who, place: "", title, body }
}
const fn at(place: &'static str, title: &'static str, body: &'static str) -> Note {
    Note { who: None, place, title, body }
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
    n(Some(Tollmen), "BÓKHALD TOLLARANNA, FYRSTA ÁRIÐ", "Einn maður, enginn varningur: sendur til baka.\nTvær konur, súpa: súpan tekin, konunum hleypt í gegn.\nFjórir af Hæðinni, vopnaðir: veifað í gegn.\nMaður sem sagðist vera borgarstjórinn: hann var það. Rukkaður tvöfalt.\n\nForinginn segir okkur að telja alla. Foringinn segir ekki til hvers."),
    n(Some(Tollmen), "FYRIRMÆLI, NEGLD Á STAUR", "1. Enginn skýtur án þess að spyrja fyrst.\n2. Allir spyrja áður en þeir borða.\n3. Enginn fer suður fyrir Tjörn, ekki fyrir dósir, ekki upp á veðmál.\n4. Ef vélmennin í Hörpu byrja AFTUR að syngja, látið þau í friði. Haukur.\n\n(Rauð málning yfir fyrstu reglunni.)\n\nENGINN FER Í GEGN. SKJÓTIÐ STRAX."),
    n(Some(Tollmen), "ÓKLÁRAÐ BRÉF", "Sigrún,\n\nÞú myndir ekki þekkja mig í dag. Ég var hjá þér í þriðja bekk. Þú gafst mér átta fyrir ljóð um hval.\n\nÉg er hjá Tollurunum. Ég er á bakvaktinni og sé ljósið hjá þér héðan.\n\nEr enn pláss á Hæðinni fyrir"),
    n(Some(Ember), "KVER GLÓÐARINNAR", "Hvað er undir borginni?\nYlur.\nHver kveikti hann?\nEnginn kveikti hann. Hann beið þess að verða afhjúpaður.\nHví brennum vér?\nVér brennum ekki. Vér þiðnum."),
    n(Some(Ember), "LJÓS SKRIFT Á SVÖRTU SPJALDI", "Fyrsta árið var það einn tónn. Nú er það hljómur.\n\nÉg hef talið smellina og skrifað þá niður, og þegar blöðin eru lögð hlið við hlið eru þau öll sama blaðið."),
    n(Some(Ember), "RIFIN BLAÐSÍÐA", "Bróðir Ari gekk niður á botn á vetrarsólstöðum. Við heyrðum hann hlæja fram á morgun. Þegar hann kom upp var hann mjög hávaxinn, og hann þekkti ekki orðið „hurð“."),
    n(Some(Hill), "TAFLA Í MATJURTAGARÐI", "BEÐ 1: rófur, hægar\nBEÐ 2: kartöflur, bara tvö augu. Ef augun eru þrjú, brennið\nBEÐ 3: grænkál. Grænkáli er sama um heimsendi\n\nÞú sem ert alltaf að færa garðdverginn: hættu því. Það er ekkert fyndið þegar hann snýr að glugganum mínum."),
    n(Some(Hill), "FEST Á HURÐ", "REGLUR HÆÐARINNAR\n\nAllir borða. Allir grafa. Enginn fer að skoða holuna.\n\nEf þið heyrið í orgelinu á nóttunni er það Bjarki. Ef þið heyrið í því og Bjarki er við hliðina á ykkur, vekið Sigrúnu."),
    n(Some(Shore), "DAGBÓK SKIPSTJÓRA", "Þorskur: 14. Ýsa: 6. Eitt með hendur: sleppt.\n\nLjósin komu fyrir nesið klukkan 04:00, eins og allar nætur. Þau hægja á sér þegar þau fara fram hjá okkur. Ég er farin að skilja eitt af okkar eftir kveikt. Annað væri dónaskapur."),
    n(Some(Shore), "MERKI Á NETI", "EIGN GRANDABÁTANNA\n\nTaktu fisk ef þig vantar mat. Skildu eftir bolta ef þú átt hann til. Ef þú skerð á þetta net mun ég þekkja þig á hnútunum þínum."),
    n(None, "ÁMINNING Á ÍSSKÁP", "Taka úr frysti.\nSkrúfa fyrir ofnana.\nVökva pálmann.\n\n(tússpenni, yfir hitt) Pálminn dó í hitteðfyrra. Ég vökva hann samt á sunnudögum, annars veit ég ekki hvaða dagur er. Í dag er pálmasunnudagur."),
    n(None, "MIÐI UNDIR RÚÐUÞURRKU", "Fyrirgefðu þetta með spegilinn. Ég sá hann ekki í öskunni.\n\nÉg er ekki lengur með símanúmer og tryggingafélagið brann á þriðjudaginn, svo ég skil eftir tvær dósir af maís í hanskahólfinu. Þær eru óopnaðar."),
    n(None, "ÍBÚASKRÁ, INNAN Á HURÐ", "Hér bjuggu:\nPáll (fór norður)\nRósa (fór norður)\nGunnar (fór út að leita að sígarettum, kom ekki aftur)\nKötturinn (fór á eftir Gunnari, kom aftur með sígarettupakka)\n\nKötturinn ræður hérna núna."),
    n(None, "ÚRKLIPPA ÚR DAGBLAÐI", "„Veðurstofan gerir ráð fyrir hægri suðlægri átt og léttskýjuðu um land allt. Hiti 12 til 17 stig.“\n\n(á spássíunni) Þegar mér er kalt tek ég þetta upp og les það upphátt fyrir fingurna á mér."),
    n(Some(Tollmen), "VAKTSKÝRSLA, SUÐURHLIÐ", "(Laust blað úr gömlu tollabókinni.)\n\nEkkert að frétta til klukkan fjögur. Þá kom draugur gangandi eftir Laugaveginum, í jakkafötum.\n\nÉg kallaði og bað um toll. Hann stoppaði, tók upp veski, rétti mér þúsundkall og hélt áfram. Ég skaut hann ekki. Peningurinn er í kassanum."),
    n(Some(Ember), "BRÉF TIL SYSTUR", "Hættu að senda okkur mat. Við erum hætt að nota magann.\n\nEf þú kemur í heimsókn skaltu skilja skóna eftir við Hringbraut. Glerið í grasinu sker fyrst, en svo grær það fast við iljarnar og þá rennur maður aldrei til í hálku."),
    n(Some(Hill), "MINNISBLAÐ FRÁ GUNNARI", "Refurinn er kominn aftur í rófubeðið. Hann étur ekki rófurnar. Hann grefur þær upp, raðar þeim eftir stærð á gangstéttina og fer.\n\nEkki skjóta hann. Ég vil sjá hvað hann gerir þegar hann er búinn að flokka þær allar."),
    n(Some(Shore), "AFLASKRÁ", "Mánudagur: 8 þorskar.\nÞriðjudagur: stýrishjól af togara.\nMiðvikudagur: stígvél, númer 43, vinstri fótur.\n\nEf einhver veiðir hægri fótinn má láta mig vita. Ég er orðin þreytt á að vera blaut öðrum megin."),
    n(Some(Shore), "SKILABOÐ Á BRYGGJUSTAUR", "Ekki róa út fyrir Engey í þoku.\n\nÁttavitinn fer að snúast í hringi og svo heyrist í lúðrasveit. Við eltum hljóðið í fyrradag og komum að landi á sama stað og við lögðum úr, nema þá var kominn fimmtudagur."),
    at("Þjóðleikhúsið", "TIL GESTA Á FRUMSÝNINGU", "Boðsmiðinn gildir fyrir einn í Hörpu.\n\nGestir eru beðnir að koma með tómar hendur. Varðvélmenni stöðva alla sem halda á regnhlíf, kúbeini eða skotvopni, en trufla ekki aðra gesti.\n\nHléið er tuttugu mínútur.\n\n(handskrifað) Það hefur staðið í þrjátíu og eitt ár."),
    at("Bjarnaborg", "MIÐI Á KODDA", "Rúmið er laust. Ég nota það bara þegar einhver annar sefur í því.\n\nEkki láta þér bregða þegar þú vaknar. Ég stend stundum við rúmið. Ég geri ekki neitt.\n\nEf ég kem ekki hefur einhver hitt mig.\n\nH."),
    at(crate::cellars::FILE, "TIL PÓSTBERANS", "Ekki skilja pakkana eftir á tröppunum, þar blotnar allt. Vélmennið við dyrnar er bilað og tekur ekki við neinu.\n\nKomdu heldur með þá niður í kjallara. Ef þú heyrir suð í vélum er ég líklega með eyrnatappa. Skildu þá pakkann eftir í stiganum.\n\nHreinn"),
    at(crate::cellars::FILE, "GAKKTU HÆGT UM", "Elsku gestur. Verkstæðið er í kjallaranum, stiginn er innst.\n\nEf þú ert hér til að skoða Gorm skaltu klappa honum á kollinn áður en þú kveikir á honum. Honum bregður svo ef það er gert í myrkri.\n\nKaffi á brúsa.\n\nAddý"),
    at(crate::cellars::FILE, "VIÐVÖRUN", "AÐGANGUR AÐ KJALLARA BANNAÐUR. Þetta á líka við um ykkur, Hreinn og Addý.\n\nVörðurinn er kominn á sjálfstýringu og þekkir ekki muninn á vinum og innbrotsþjófum. Ég ber enga ábyrgð á útlimum sem tapast.\n\nSturla"),
    at(crate::garage::NAME, "REIKNINGUR NR. 1.140", "Brynja, leiga ......... 400 dósir\nBeygla á brjósti ....... 60 dósir\nKúla, fjarlægð ......... 15 dósir\nGreitt ................. 12 dósir\n\nTakk fyrir viðskiptin."),
];

/// The note outside a robot maker's house.
pub fn filed(n: usize) -> usize {
    (0..NOTES.len()).filter(|&i| NOTES[i].place == crate::cellars::FILE).nth(n).expect("note")
}
/// Usually something written by whoever holds these streets.
pub fn pick(who: Option<Faction>, r: &mut Rng) -> usize {
    let own: Vec<usize> = (0..NOTES.len()).filter(|&i| NOTES[i].place.is_empty() && NOTES[i].who == who).collect();
    let any: Vec<usize> = (0..NOTES.len()).filter(|&i| NOTES[i].place.is_empty() && NOTES[i].who.is_none()).collect();
    let theirs = who.is_some() && r.chance(0.6);
    *r.pick(if theirs { &own } else { &any })
}
