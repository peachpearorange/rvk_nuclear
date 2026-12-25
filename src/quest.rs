//! The quests and everyone's lines.
use crate::items::*;
use crate::npc::Who;
use crate::perks::QUEST;
use crate::player::*;
use crate::stories::{HELGI, ROOF, WATCH};
use crate::timemachine::Rig;
use std::collections::BTreeSet;

#[derive(Default, PartialEq, Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub enum Quest {
    #[default]
    FindHill,
    GetController,
    Done,
}
#[derive(Clone, Copy)]
pub enum Act {
    Go(u32),
    Bye,
    Accept,
    HandOver,
    Seek,
    Launch,
    Heal,
    Decontaminate,
    WantRecord,
    Play,
    /// He never hears what is on it, or does and puts it away.
    Dance,
    Shelve,
    TellOtto,
    Trade,
    Join,
    Wait,
    GoHome,
    /// Off whatever you are hooked on.
    Wean,
    /// Lúlli's packages: take them along, hand one over, and be paid.
    Courier,
    Deliver,
    Collect,
}

/// What has happened in the smaller stories.
#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub enum Mark {
    /// Marteinn waits for the fifth record.
    Record,
    /// He plays it, or something else.
    Played,
    Dance,
    /// Harpa's robots have greeted you.
    Welcome,
    /// You have stood beside the third, and Ottó knows.
    Beside,
    Third,
    /// You deliver for Lúlli, these have had theirs, and he has paid.
    Courier,
    Sigrun,
    Helgi,
    Geiri,
    Paid,
    LulliDead,
}
pub type Marks = BTreeSet<Mark>;

/// Ísleifur's time machine.
#[derive(Default, PartialEq, Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub enum Machine {
    #[default]
    Unmet,
    Seeking,
    /// He has been sent off.
    Gone,
}
/// What it needs, and the building each lies in.
pub const PARTS: [(Item, &str); 3] = [(Item::AtomClock, "Raunvísindastofnun"), (Item::RadioTube, "Loftskeytastöð"), (Item::MagnetCoil, "Barnaspítali Hringsins")];
fn all_parts(bag: &Bag) -> bool {
    PARTS.iter().all(|(i, _)| bag.count(*i) > 0)
}

const PAY: &str = "Sæktu launin til Lúlla í apótekinu á Laugavegi";
/// Lúlli's customers, what to do, and where.
const ROUND: [(Who, Mark, &str, &str); 3] = [
    (Who::Sigrun, Mark::Sigrun, "Færðu Sigrúnu kókaínið", "Hallgrímskirkja"),
    (HELGI.0, Mark::Helgi, "Færðu Helga kókaínið, uppi á þaki", ROOF),
    (Who::Geiri, Mark::Geiri, "Færðu Geira kókaínið, norðan við Hlemm", WATCH),
];
/// How many still wait for theirs.
fn waiting(marks: &Marks) -> u32 {
    ROUND.iter().filter(|r| !marks.contains(&r.1)).count() as u32
}
/// Delivering, and neither paid nor out of an employer.
fn delivering(marks: &Marks) -> bool {
    marks.contains(&Mark::Courier) && !marks.contains(&Mark::Paid) && !marks.contains(&Mark::LulliDead)
}

/// What there is to do, each with the name of the place where.
pub fn goals(q: Quest, m: Machine, marks: &Marks, bag: &Bag) -> Vec<(String, &'static str)> {
    let mut to = vec![];
    match q {
        Quest::FindHill => to.push(("Finndu fólkið í Hallgrímskirkju".into(), "Hallgrímskirkja")),
        Quest::GetController if bag.count(Item::PumpController) > 0 => to.push(("Færðu Sigrúnu dælustýringuna".into(), "Hallgrímskirkja")),
        Quest::GetController => to.push(("Finndu dælustýringu í rústum Hörpu".into(), "Harpa")),
        Quest::Done => {}
    }
    match m {
        Machine::Seeking if all_parts(bag) => to.push(("Færðu Ísleifi það sem vantaði".into(), "Arnarhóll")),
        Machine::Seeking => to.extend(PARTS.iter().filter(|(i, _)| bag.count(*i) == 0).map(|(i, at)| (format!("{}: {at}", i.def().name), *at))),
        _ => {}
    }
    if marks.contains(&Mark::Record) && !marks.contains(&Mark::Played) && !marks.contains(&Mark::Dance) {
        to.push(if bag.count(Item::Record) > 0 { ("Færðu Marteini fimmtu plötuna".into(), "Hljómskálinn") } else { ("Finndu fimmtu plötuna í Safnahúsinu".into(), "Safnahúsið") });
    }
    if delivering(marks) {
        to.extend(ROUND.iter().filter(|r| !marks.contains(&r.1)).map(|r| (r.2.into(), r.3)));
        if waiting(marks) == 0 {
            to.push((PAY.into(), "Laugavegur"));
        }
    }
    to
}

/// The quest page: what you have been asked to do and how far along it is, then what is finished.
pub fn journal(q: Quest, m: Machine, marks: &Marks, bag: &Bag) -> String {
    let has = |i: Item| bag.count(i) > 0;
    let mut all = vec![("Ljósið á hæðinni", q != Quest::FindHill, vec![("Finndu fólkið í Hallgrímskirkju".to_string(), false)])];
    if q != Quest::FindHill {
        all.push(("Heitt vatn", q == Quest::Done, vec![("Finndu dælustýringu í rústum Hörpu".into(), has(Item::PumpController)), ("Færðu Sigrúnu dælustýringuna".into(), false)]));
    }
    if m != Machine::Unmet {
        let parts = PARTS.iter().map(|(i, at)| (format!("{}: {at}", i.def().name), has(*i)));
        all.push(("Morguninn áður", m == Machine::Gone, parts.chain([("Færðu Ísleifi það sem vantaði".into(), false)]).collect()));
    }
    if marks.contains(&Mark::Record) {
        let done = marks.contains(&Mark::Played) || marks.contains(&Mark::Dance);
        all.push(("Fimmta platan", done, vec![("Finndu fimmtu plötuna í Safnahúsinu".into(), has(Item::Record)), ("Færðu Marteini fimmtu plötuna".into(), false)]));
    }
    if marks.contains(&Mark::Courier) {
        let steps = ROUND.iter().map(|r| (r.2.into(), marks.contains(&r.1)));
        all.push(("Heimsending", !delivering(marks), steps.chain([(PAY.into(), false)]).collect()));
    }
    let mut s = String::new();
    for (name, _, steps) in all.iter().filter(|a| !a.1) {
        s += &format!("{}\n", name.to_uppercase());
        steps.iter().for_each(|(t, done)| s += &format!("  [{}] {t}\n", if *done { "x" } else { " " }));
        s += "\n";
    }
    if all.iter().any(|a| a.1) {
        s += "LOKIÐ\n";
        all.iter().filter(|a| a.1).for_each(|a| s += &format!("  {}\n", a.0));
    }
    s
}

/// What people in the small settlements have to say: a greeting, a question to it, and the answer.
const SETTLERS: [((&str, &str), &str); 13] = [
    (("Þú gekkst ekki í gegnum neitt á leiðinni upp. Gott. Hálft af þessu er bárujárn og hinn helmingurinn er bjartsýni.", "Hver smíðaði þetta?"), "Við öll. Þegar gólfið gaf sig lögðum við annað gólf ofan á gatið. Þegar þakið fór settum við bíldyr í staðinn. Húsið er orðið meira viðgerð en hús."),
    (("Komdu inn úr vindinum. Hér rænir enginn neinn, það er ekkert að hafa.", "Af hverju búið þið hér?"), "Veggirnir voru til. Það er meira en flestir geta sagt. Og draugarnir eru latir við að klifra."),
    (("Ertu að selja eitthvað? Nei? Þá ertu fyrsti gesturinn á árinu sem er það ekki.", "Hverjir koma hingað?"), "Fólk frá Skroti, með málm. Tollarar, með reikning. Refir, með tennur. Ég kann best við refina, þeir ljúga ekki."),
    (("Farðu varlega við brúnina. Við misstum stól þar niður í fyrra, og það var góður stóll.", "Hvernig er útsýnið?"), "Á heiðskírum degi sérðu allt sem er farið. Á kvöldin sérðu ljósið í Hallgrímskirkju. Við horfum meira á kvöldin."),
    (("Heyrirðu tifið? Ekki ég heldur. Þess vegna settumst við að hérna.", "Hvar er óhætt að fara um?"), "Fylgdu vörðunum. Haltu þig vestan við gíginn þegar vindurinn er að austan, og farðu inn þegar rignir. Og treystu aldrei rauðri málningu."),
    (("Þú ert með byssu. Það er í lagi. Haltu henni bara niðri, börnin eru sofandi.", "Eru börn hér?"), "Tvö. Þau hafa aldrei séð tré með laufum. Þau halda að við höfum fundið þau upp, eins og jólasveinana."),
    (("Ef þú ert með dósir, þá er ég með sögur. Ef þú ert ekki með dósir, þá er ég samt með sögur.", "Segðu mér eina."), "Afi var á vakt í Perlunni um morguninn. Hann sagði að fuglarnir hefðu farið fyrst, allir í einu, klukkutíma áður. Eins og einhver hefði sagt þeim frá."),
    (("Við erum bara nokkur. Við tökum ekki pláss frá neinum.", "Láta Tollararnir ykkur í friði?"), "Þeir komu einu sinni og töldu okkur. Svo töldu þeir þrepin upp til okkar og fóru heim. Hæð er besta vörnin gegn letingjum."),
    (("Þetta þak hélt í nótt. Ég segi það á hverjum morgni, og einn daginn hef ég rangt fyrir mér.", "Vantar ykkur eitthvað?"), "Nagla. Alltaf nagla. Og kaffi, en það er eins og að biðja um tunglið."),
    (("Ég hélt þú værir Lilla. Hún fór að sækja vatn. Það var á þriðjudaginn.", "Á ég að svipast um eftir henni?"), "Nei. Hún gerir þetta stundum. Hún kemur aftur með vatn og segir ekkert, og við spyrjum ekki."),
    (("Áttu nokkuð skrúfjárn? Nei, slepptu því, ég nota hnífinn aftur.", "Hvað ertu að gera við?"), "Útvarp. Það nær engu nema suði, en ljósið á skífunni er grænt og fallegt. Við kveikjum á því þegar við borðum, eins og kerti."),
    (("Ekki stíga á þessa fjöl, hún er bara til skrauts. Stígðu á bitann.", "Er húsið að hrynja?"), "Það hefur verið að hrynja í tuttugu ár. Það flýtir sér ekkert. Við setjum fötu undir lekann og færum hana þegar vindurinn snýst."),
    (("Við fundum tekassa í gær. Það er pappírsbragð af því, en það er heitt.", "Hvar funduð þið það?"), "Í bókabúð á Laugavegi. Það sátu þrír við borð í kaffihorninu og höfðu ekki snert kökugafflana. Þau hafa verið að bíða eftir þeim fjórða."),
];

pub fn line(who: Who, node: u32, q: Quest, m: Machine, marks: &Marks, bag: &Bag) -> (&'static str, Vec<(&'static str, Act)>) {
    let (says, mut answers) = script(who, node, q, m, marks, bag);
    if node == 0 && delivering(marks) && bag.count(Item::Cocaine) > 0 && ROUND.iter().any(|r| r.0 == who && !marks.contains(&r.1)) {
        answers.insert(0, ("Sending frá Lúlla. (1 Kókaín)", Act::Deliver));
    }
    (says, answers)
}
/// Where the one who got a package says thanks.
const THANKS: u32 = 30;
fn script(who: Who, node: u32, q: Quest, m: Machine, marks: &Marks, bag: &Bag) -> (&'static str, Vec<(&'static str, Act)>) {
    use Act::*;
    let has = |m| marks.contains(&m);
    match (who, node) {
        (Who::Sigrun, THANKS) => (
            "Í vasann hjá mér, ekki á borðið. Þú sást ljósið hérna uppi, á hverju kvöldi. Einhver þarf að vaka yfir því. Ég er sextíu og átta ára. Hvernig hélstu að ég færi að þessu?",
            vec![("Ég segi engum frá.", Bye)],
        ),
        (Who::Settler(_), THANKS) => (
            "Frá Lúlla? Þá stend ég vaktina í nótt líka. Einhver þarf að horfa í allar áttir í einu. Ég svaf síðast á sunnudaginn, og þá misstum við stigann.",
            vec![("Reyndu að sofa.", Bye)],
        ),
        (Who::Geiri, THANKS) => ("Loksins. Ef foringinn spyr, þá varstu refur.", vec![("Bless.", Bye)]),
        (Who::Geiri, 0) => (
            "Ekki svona hátt. Hinir eru hérna rétt fyrir sunnan og þeir skjóta fyrst. Ég ætti að gera það líka, en ég er á bakvakt.",
            vec![("Af hverju skýtur þú ekki?", Go(1)), ("Bless.", Bye)],
        ),
        (Who::Geiri, _) => ("Foringinn telur skotin á kvöldin. Ef það vantar eitt þarf ég að skrifa skýrslu. Þú ert ekki skýrslunnar virði, ekki taka því illa.", vec![("Alls ekki.", Bye)]),
        (Who::Lulli, 0) if delivering(marks) && waiting(marks) == 0 => ("Þrjú nöfn, þrjú strik. Það er sjaldgæfara en þú heldur. Gjörðu svo vel, hundrað og fimmtíu krónur, eins og um var samið.", vec![("Takk.", Collect)]),
        (Who::Lulli, 0) if delivering(marks) && bag.count(Item::Cocaine) < waiting(marks) => (
            "Ég taldi þrjá skammta ofan í pokann. Nú eru þeir færri en viðskiptavinirnir sem bíða. Ég spyr einskis. En það sem vantar kaupir þú hjá mér, eins og aðrir.",
            vec![("Hvað áttu til sölu?", Trade), ("Ég redda þessu.", Bye)],
        ),
        (Who::Lulli, 0) if delivering(marks) => (
            "Sigrún í Hallgrímskirkju, Helgi á þakinu, Geiri norðan við Hlemm. Ég strika yfir nöfnin þegar þú kemur aftur.",
            vec![("Hvað áttu til sölu?", Trade), ("Ég er á leiðinni.", Bye)],
        ),
        (Who::Lulli, 0) if has(Mark::Paid) => (
            "Góðan dag. Viðskiptavinirnir spyrja eftir þér. Yfirleitt spyrja þeir bara eftir mér. Hvað má bjóða þér?",
            vec![("Hvað áttu til sölu?", Trade), ("Ert þú lyfjafræðingur?", Go(1)), ("Ekkert. Bless.", Bye)],
        ),
        (Who::Lulli, 0) => (
            "Góðan dag. Þetta var apótek og er það enn. Það er engin biðröð, svo þú mátt sleppa því að taka númer. Hvað má bjóða þér?",
            vec![("Hvað áttu til sölu?", Trade), ("Ert þú lyfjafræðingur?", Go(1)), ("Vantar þig aðstoð?", Go(2)), ("Ekkert. Bless.", Bye)],
        ),
        (Who::Lulli, 2) => (
            "Með heimsendingar, já. Þrír skammtar af kókaíni, þrír viðskiptavinir, allt greitt fyrir fram. Sigrún í Hallgrímskirkju. Helgi, hann býr uppi á þaki hér austar við götuna. Og Geiri, hann er Tollari og bíður einn norðan við Hlemm. Ekki rugla honum saman við hina. Þú færð hundrað og fimmtíu krónur þegar allir hafa fengið sitt. Ég tel.",
            vec![("Ég skal fara með þetta.", Courier), ("Kannski seinna.", Bye)],
        ),
        (Who::Lulli, _) => (
            "Nei. Þeir dóu. Ég var á kassanum um helgar. Þegar fólk hélt áfram að koma fannst mér ókurteist að loka. Ég skrifa allt niður, hver fær hvað og hversu mikið. Það er munurinn á apóteki og hinu.",
            vec![("Eitt enn.", Go(0))],
        ),
        (Who::Sigrun, 0) => match q {
            Quest::FindHill => (
                "Ekki ertu frá þeim á Austurvelli, þá hefðirðu komið inn skjótandi. Undan Landakoti? Við héldum að það skýli væri gröf. Sestu. Veggirnir eru þykkir og rykið heldur sig úti, að mestu.",
                vec![("Hvað kom fyrir borgina?", Go(1)), ("Þú lítur út fyrir að vanta eitthvað.", Go(2)), ("Bless.", Bye)],
            ),
            Quest::GetController if bag.count(Item::PumpController) > 0 => ("Er þetta það sem ég held að það sé?", vec![("Ein dælustýring. Varla sviðin.", HandOver), ("Ekki strax.", Bye)]),
            Quest::GetController => ("Einhvers staðar í glerhaugnum þar sem Harpa stóð, niðri við höfn. Varaðu þig á varðvélmennunum, þau halda enn að það sé frumsýningarkvöld.", vec![("Hvað kom fyrir borgina?", Go(1)), ("Ég er að vinna í því.", Bye)]),
            Quest::Done => ("Finnurðu þetta? Gólfið er volgt. Í fyrsta sinn í níu vetur. Þú átt rúm hér svo lengi sem hér er til.", vec![("Hvað kom fyrir borgina?", Go(1)), ("Bless.", Bye)]),
        },
        (Who::Sigrun, 1) => (
            "Ein sprengja, á flugvöllinn. Fimmtán kílótonn, giskar Bjarki á, miðað við stærðina á holunni. Hæðin tók það versta af Laugaveginum. Allt sunnan við Tjörnina bara... lagðist niður. Svo snerist vindurinn og það rigndi svörtu yfir Hlíðarnar í tvo daga.",
            vec![("Hver myndi sprengja Reykjavík?", Go(3)), ("Aftur að hinu.", Go(0))],
        ),
        (Who::Sigrun, 2) => (
            "Hita. Borholan undir okkur er ennþá níutíu gráður, en dælustýringin brann yfir. Í Hörpu var alveg eins stýring. Nú er Harpa glerhaugur, en hún liggur þar enn. Komdu með hana og þú færð riffilinn hans pabba, ég er orðin of gömul til að hitta neitt. Og ef þú ferð yfir Arnarhól: maðurinn þar er ekki hættulegur. Bara upptekinn.",
            vec![("Ég næ í hana.", Accept), ("Leyfðu mér að hugsa málið.", Bye)],
        ),
        (Who::Sigrun, _) => (
            "Enginn. Allir. Útvarpið sagði að þetta væru mistök, svo sagði útvarpið ekki neitt. Það skrýtna er að holan tifar hærra með hverju árinu. Ekki lægra. Hærra.",
            vec![("Aftur að hinu.", Go(0))],
        ),
        (Who::Bjarki, 0) => (
            "Bjarki. Ég var tannlæknir. Nú er ég spítalinn. Hvar er þér illt?",
            vec![("Tjaslaðu mér saman.", Heal), ("Ég lýsi í myrkri. (1 Geislaskol)", Decontaminate), ("Ég losna ekki við lyfin.", Wean), ("Hvað áttu til sölu?", Trade), ("Einhver ráð?", Go(1)), ("Hvergi. Bless.", Bye)],
        ),
        (Who::Bjarki, _) => (
            "Taktu í sundur það sem þú finnur. Það er vinnubekkur við vegginn. Glerið úr myndavél og innyflin úr ónýtri fartölvu eru meira virði en tækin voru ný. Vertu inni þegar tifið byrjar. Og draugarnir? Þeir voru fólk. Þeim er sama um gíginn. Þeim líður vel þar.",
            vec![("Takk.", Bye)],
        ),
        (Who::Una, 0) => (
            "Sestu hjá mér. Skipið snýr nefnilega rétt. Allir aðrir í þessari borg horfa á holuna. Sólfarið horfir á hafið.",
            vec![("Ertu ekki hrædd hérna úti?", Go(1)), ("Hvað hefurðu séð?", Go(2)), ("Bless.", Bye)],
        ),
        (Who::Una, 1) => ("Refirnir koma í rökkrinu. Sumir stórir eins og folöld, og sköllóttir. Þeir snerta mig aldrei. Ég gaf einum að éta, áður fyrr.", vec![("Einmitt.", Go(0))]),
        (Who::Stella, 0) => (
            "Passaðu þig á köðlunum. Ef þú ert frá Tollurunum erum við búin að borga. Ef þú ert frá holunni, snúðu við. Ef þig vantar mat, sestu.",
            vec![("Hvað ertu með til sölu?", Trade), ("Hverjir eru Tollararnir?", Go(1)), ("Hvað er að fólkinu við holuna?", Go(2)), ("Af hverju að búa í bát sem getur ekki siglt?", Go(3)), ("Góðan byr.", Bye)],
        ),
        (Who::Stella, 1) => ("Strákar með skrotveggi. Þeir halda Austurvelli og Hlemmi og rukka fyrir að ganga á milli. Þetta var einu sinni nágrannavarsla, hvort sem þú trúir því eða ekki. Varslan entist. Nágrannarnir ekki.", vec![("Eitt enn.", Go(0))]),
        (Who::Stella, 2) => (
            "Glóðin. Þau segja að það sé hlýtt þarna niðri, og það er það. Þau sitja við hana þangað til þeim er orðið sama. Þau sem sitja lengst verða stór. Haugbúar, hefði amma sagt. Ekki berjast við haugbúa á bersvæði. Farðu inn, þeir komast ekki um dyrnar.",
            vec![("Eitt enn.", Go(0))],
        ),
        (Who::Stella, _) => ("Hún sigldi beint hingað upp á öldunni. Tólf metra dýpi undir bát sem þurfti fjóra. Allt sem ég á var um borð, svo ég sá aldrei ástæðu til að fara í land.", vec![("Eitt enn.", Go(0))]),
        (Who::Gunnar, 0) => (
            "Varlega, þetta er rófa. Og þetta líka. Allt sem þú stendur nálægt er rófa.",
            vec![("Hvernig getur eitthvað vaxið hérna?", Go(1)), ("Er óhætt að vera á ferð hér í kring?", Go(2)), ("Ég skal gá hvar ég stíg.", Bye)],
        ),
        (Who::Gunnar, 1) => ("Við skófum efsta hálfa metrann af og hentum honum yfir vegginn. Vorum sex í fjögur sumur. Nú ræktum við í því sem jöklarnir skildu eftir. Það er steinbragð af þessu, en það tifar ekki.", vec![("Eitt enn.", Go(0))]),
        (Who::Gunnar, _) => ("Fylgdu vörðunum með appelsínugulu tuskunum, þær merkja leiðir sem fólk hefur gengið án þess að tifa. Hvít málning er okkar. Rauð málning, hafðu dósir tilbúnar. Græn málning, snúðu við.", vec![("Eitt enn.", Go(0))]),
        (Who::Kari, 0) => (
            "Hendurnar þar sem ég sé þær. Gott. Þurrkaðu nú af þér, það er sprengja þarna inni og Ragna er nýbúin að sópa í kringum hana.",
            vec![("Sprengja?", Go(1)), ("Hverjum haldið þið úti?", Go(2)), ("Búið að þurrka.", Bye)],
        ),
        (Who::Kari, 1) => ("Allir segja að ein hafi fallið á okkur. Þær voru tvær. Þessi lenti á fótboltavellinum og lá þar. Pabbi gekk að henni og bankaði. Þetta er svoleiðis bær.", vec![("Einmitt.", Go(0))]),
        (Who::Kari, _) => ("Tollurum, aðallega. Þeir eru með virki úr timbri fyrir utan Hlemm. Draugarnir trufla okkur ekki. Þeir koma upp að veggnum, hlusta smástund og fara heim.", vec![("Einmitt.", Go(0))]),
        (Who::Ragna, 0) => (
            "Þetta er Skrot. Hver einasta plata hér var eitthvað annað einu sinni. Hliðið var Boeing. Hvort ertu hér til að kaupa, selja eða spyrja til vegar?",
            vec![("Kaupa og selja.", Trade), ("Af hverju að byggja í kringum sprengju?", Go(1)), ("Það eru tómar búðir út um alla borg.", Go(2)), ("Bara að skoða.", Bye)],
        ),
        (Who::Ragna, 1) => ("Af því að enginn rænir bæ með sprengju í. Tollararnir komu einu sinni, fjörutíu talsins. Ottó stóð uppi á henni með hamar og bað þá að fara. Þeir fóru.", vec![("Eitt enn.", Go(0))]),
        (Who::Ragna, _) => ("Það vorum við, fyrstu tíu árin. Fjórar fjölskyldur, eldur, þvottasnúra. Sumir veiktust. Sumir borguðu of seint. Þeir klóku komu hingað og tóku þakið með sér.", vec![("Eitt enn.", Go(0))]),
        (Who::Otto, 0) => (
            "Uss. Leggðu höndina á hana. Svona nú. Volg, ekki satt?",
            vec![("Mun hún springa?", Go(1)), ("Hvað þýðir NR 2?", Go(if marks.contains(&Mark::Third) { 5 } else { 2 })), ("Ég hef hendurnar bara hjá mér.", Bye)],
        ),
        (Who::Otto, 1) => ("Ég var rafvirki. Ég hef tekið hlífina af. Það er engin kveikja í henni. Það er enginn staður fyrir kveikju í henni. Einhver lét þetta falla á okkur af mikilli vandvirkni, og þetta er ekki sprengja.", vec![("Hvað er þetta þá?", Go(3))]),
        (Who::Otto, 2) => (
            "Að það var til númer eitt. Þú hefur séð holuna. Ég hugsa oft um hver var að telja, og hversu langt var talið.",
            if has(Mark::Beside) { vec![("Ég fann aðra. Það stendur NR 3 á henni.", Go(4)), ("Hm.", Go(0))] } else { vec![("Hm.", Go(0))] },
        ),
        (Who::Otto, 4) => (
            "Í Tjörninni? Þar hef ég staðið og hlustað. Ég hélt að þær skiptust á tvær, en það vantaði alltaf slag. Nú veit ég hvað þögnin var. Óðstu út í? Taktu þetta, ég nota það aldrei.",
            vec![("Takk. Hversu langt var talið, heldurðu?", TellOtto)],
        ),
        (Who::Otto, 5) => ("Þú spyrð hversu langt var talið. Fyrst hélt ég tvær, svo þrjár. Nú er ég hættur að halda. En ég er farinn að sofa í skónum.", vec![("Það er sennilega vissara.", Go(0))]),
        (Who::Otto, _) => ("Hún raular. Lágt, alla nóttina. Holan á flugvellinum raular líka. Ég hef staðið mitt á milli með lokuð augun. Þær skiptast á.", vec![("Ég ætti að fara.", Bye)]),
        (Who::Disa, 0) => (
            "Sestu hvar sem eitthvað heldur þér. Það er súpa. Það var súpa í gær. Ef þér blæðir, láttu blæða á dúkinn, hann má þurrka.",
            vec![("Geturðu tjaslað mér saman?", Heal), ("Hvað ertu með á boðstólum?", Trade), ("Eitthvað að frétta?", Go(1)), ("Ekkert fyrir mig.", Bye)],
        ),
        (Who::Disa, 2) => ("Ekki þá sem eiga miða. Kári sá mann ganga beint í gegnum þau með boðsmiða úr Þjóðleikhúsinu og tómar hendur. Þau hneigðu sig. Svo tók hann upp byssuna, og þá var kurteisin búin.", vec![("Tómar hendur. Ég man það.", Bye)]),
        (Who::Disa, _) => ("Vélmennin í Hörpu eru byrjuð á nýrri dagskrá. Kári heyrði í þeim frá Sæbrautinni. Mahler, segir hann, og þau skilja eftir þagnir svo áheyrendur geti hóstað.", vec![("Skjóta þau áheyrendurna líka?", Go(2)), ("Gott hjá þeim.", Bye)]),
        (Who::Isleifur, 0) => match m {
            Machine::Seeking if all_parts(bag) => (
                "Þú fannst þetta. Allt saman. Leyfðu mér að halda á klukkunni. Heyrirðu? Hún gengur enn.",
                vec![("Þá er ekki eftir neinu að bíða.", Launch), ("Hvað gerist ef þetta virkar?", Go(3)), ("Ekki strax.", Bye)],
            ),
            Machine::Seeking => (
                "Klukkan er í Raunvísindastofnun. Lampinn í Loftskeytastöðinni. Spólan á Barnaspítalanum. Ég fer ekkert á meðan. Það er einmitt vandinn.",
                vec![("Segðu mér aftur til hvers þetta er.", Go(1)), ("Ég er að leita.", Bye)],
            ),
            _ => (
                "Passaðu þig á snúrunum. Fólk heldur að þetta sé listaverk. Þetta er tímavél, og hún er næstum tilbúin. Hún er búin að vera næstum tilbúin í ellefu ár.",
                vec![("Tímavél?", Go(1)), ("Hvað vantar í hana?", Go(2)), ("Gangi þér vel.", Bye)],
            ),
        },
        (Who::Isleifur, 1) => (
            "Ég ætla aftur til morgunsins áður. Ef ég næ í réttan mann í síma fellur engin sprengja. Og ef enginn hlustar get ég að minnsta kosti staðið á Lækjartorgi og öskrað á fólk að fara niður í kjallara.",
            vec![("Hvað vantar í hana?", Go(2)), ("Eitt enn.", Go(0))],
        ),
        (Who::Isleifur, 2) => (
            "Þrennt. Atómklukku, hún var í Raunvísindastofnun, vestur við Háskóla. Sendilampa úr gömlu Loftskeytastöðinni þar rétt hjá. Og segulspólu úr segulómtækinu á Barnaspítalanum. Húsin eru rústir, en enginn annar hefur haft not fyrir þetta.",
            vec![("Ég skal leita.", Seek), ("Kannski seinna.", Bye)],
        ),
        (Who::Isleifur, _) => ("Þá varst þú aldrei undir Landakoti, og við hittumst aldrei. Ég biðst afsökunar á því, fyrir fram.", vec![("Eitt enn.", Go(0))]),
        (Who::Marteinn, 0) if has(Mark::Played) => (
            "Hún byrjar á veðrinu. Vindur hægur, skyggni gott. Ég læt hana ganga. Kannski kemur einhver og sest við Tjörnina og segir ekki neitt.",
            vec![("Þetta var þá endirinn.", Go(6)), ("Bless.", Bye)],
        ),
        (Who::Marteinn, 0) if has(Mark::Dance) => (
            "Ég fann eina danslagaplötu undir gólfinu. Hún er ekki endirinn á neinu. Það er ágætt.",
            if bag.count(Item::Record) > 0 { vec![("Fimmta platan er ekki brotin. Hún er hér.", Go(4)), ("Bless.", Bye)] } else { vec![("Bless.", Bye)] },
        ),
        (Who::Marteinn, 0) if has(Mark::Record) && bag.count(Item::Record) > 0 => (
            "Fannstu hana?",
            vec![("Já. Gjörðu svo vel.", Play), ("Já, en það er búið að skera yfir hana.", Go(4)), ("Nei. Hún var brotin.", Dance), ("Ekki strax.", Bye)],
        ),
        (Who::Marteinn, 0) if has(Mark::Record) => (
            "Safnahúsið er austan við Arnarhól, stóra hvíta húsið. Platan er merkt með fimm. Farðu varlega með hana. Hún hefur beðið nógu lengi.",
            vec![("Ég er að leita.", Bye)],
        ),
        (Who::Marteinn, 0) => (
            "Passaðu þig á snúrunni. Hér æfði lúðrasveitin einu sinni. Nú erum við bara tvö eftir, ég og gjallarhornið.",
            vec![("Ég kem undan Landakoti.", Go(1)), ("Hvað ætlarðu að spila?", Go(2)), ("Bless.", Bye)],
        ),
        (Who::Marteinn, 1) => (
            "Úr skýlinu? Þá eruð það þið. Fjórar plötur í láni, aldrei skilað. Ég átti plötubúðina. Sektin stendur í fimm hundruð sextíu og fimm þúsund krónum, en ég skal fella hana niður ef þú svarar mér einu: tókuð þið aldrei eftir því að það vantaði endinn?",
            vec![("Vantaði endinn?", Go(3))],
        ),
        (Who::Marteinn, 2) => ("Ekkert. Ég á grammófón, gjallarhorn og enga plötu. Þær bestu voru í láni þegar þetta gerðist. Einhverjir í skýli hinum megin við Tjörnina.", vec![("Það vorum við.", Go(1)), ("Leitt að heyra. Bless.", Bye)]),
        (Who::Marteinn, 3) => (
            "Þær voru fimm í kassanum. Sú fimmta var í viðgerð í Safnahúsinu. Þrjátíu og eitt ár hafið þið hlustað á þetta, og þú veist ekki hvernig það endar. Ég er farinn að gleyma því sjálfur.",
            vec![("Ég skal ná í hana.", WantRecord), ("Kannski seinna.", Bye)],
        ),
        (Who::Marteinn, 4) => (
            "Skera yfir hana? Hvað er þá á henni?",
            vec![("Flugturninn. Síðustu mínúturnar.", Go(5))],
        ),
        (Who::Marteinn, 5) => (
            "Ég þekkti röddina í turninum. Það gerðu allir, hún las líka veðrið í símann. Ég gæti spilað þetta yfir alla Tjörnina. Eða ég gæti látið það vera. Þú hefur haldið á henni, ekki ég. Hvað finnst þér?",
            vec![("Spilaðu hana. Einhver ætti að heyra þetta.", Play), ("Settu eitthvað annað á.", Shelve)],
        ),
        (Who::Marteinn, _) => ("Já. Ekki sá sem ég mundi eftir. En þið höfðuð byrjunina hjá ykkur allan tímann, og nú er þetta allt á sama stað.", vec![("Bless.", Bye)]),
        (Who::Halldor, 0) => (
            "Fyrirgefðu. Ég ætlaði ekki að vekja þig. Ég kemst bara á fætur þegar einhver annar sefur.",
            vec![("Hver ert þú?", Go(1)), ("Hvar ertu annars?", Go(2)), ("Sofðu rótt.", Bye)],
        ),
        (Who::Halldor, 1) => ("Halldór. Klefi fjögur í Hegningarhúsinu. Þau opnuðu fyrir okkur og sögðu okkur að fara, en veggirnir voru þykkir svo ég var kyrr. Þeir héldu næstum öllu úti.", vec![("Hvar ertu annars?", Go(2)), ("Sofðu rótt.", Bye)]),
        (Who::Halldor, 2) => (
            "Ég ligg þar enn, innst inni. Ef þú kemur þekki ég þig ekki, og þá stend ég upp. Hinum megin í húsinu faldi ég geislaskol, þrjá skammta. Taktu þá. En komdu ekki nær mér en þú þarft.",
            vec![("Og ef þú vaknar?", Go(3)), ("Ég læðist.", Bye)],
        ),
        (Who::Halldor, _) => ("Þá skaltu hlaupa. Hitt væri líka í lagi. En þá stendur enginn hér næst, og mér finnst gott að standa.", vec![("Ég læðist.", Bye)]),
        (Who::Hekla, 0) => (
            "Hvað vilt þú? Ef þú ætlar að selja rusl skaltu tala við hin. Ég hangi bara hérna við hliðið og reyni að gleyma því að ég þekki helminginn af fólkinu sem ég hef rænt.",
            vec![("Varstu í Tollurunum?", Go(1)), ("Komdu með mér.", Join), ("Bless.", Bye)],
        ),
        (Who::Hekla, 1) => (
            "Tollurinn hækkaði. Fyrst tókum við dósamat. Svo vopn. Svo vildi foringinn taka skóna af gömlum manni í frosti. Ég skaut foringjann í fótinn og gekk í burtu.",
            vec![("Komdu með mér.", Join), ("Bless.", Bye)],
        ),
        (Who::Hekla, 10) => (
            "Þessi borg var víst falleg einu sinni. Nú er hún bara grá. Eins gott að mér líkar grátt.",
            vec![("Bíddu hér.", Wait), ("Farðu heim í Skrot.", GoHome), ("Höldum áfram.", Bye)],
        ),
        (Who::Hekla, _) => ("Þú ert á lífi. Ég var hætt að veðja á það.", vec![("Komdu með mér.", Join), ("Farðu heim í Skrot.", GoHome), ("Bíddu aðeins lengur.", Bye)]),
        (Who::Thordis, 0) => (
            "Góðan dag. Hvað er bilað?",
            vec![("Hvað áttu til sölu?", Trade), ("Hverjir eru í brynjunum?", Go(1)), ("Hvað kostar viðgerð?", Go(2)), ("Hvar lærðuð þið þetta?", Go(3)), ("Ekkert. Bless.", Bye)],
        ),
        (Who::Thordis, 1) => ("Viðskiptavinir. Fólk sem vantaði eitthvað og gat ekki borgað strax. Nú vinnur það upp í. Brynjan er líka á reikningnum, og hún er ekki ódýr.", vec![("Eitt enn.", Go(0))]),
        (Who::Thordis, 2) => ("Fyrsta viðgerðin kostar næstum ekkert. Við gerum við dælur og ofna um alla borg, og hér skuldar enginn neitt sem hann skrifaði ekki undir. Ég á allar undirskriftirnar.", vec![("Eitt enn.", Go(0))]),
        (Who::Thordis, _) => ("Hér. Þetta var skóli fyrir vélstjóra. Rennibekkirnir stóðu í kjallaranum og teikningarnar að brynjunni voru í tölvu. Við lásum leiðbeiningarnar. Það hafði enginn annar gert.", vec![("Eitt enn.", Go(0))]),
        (Who::Suit(0), 0) => ("Ekki banka í brynjuna. Beyglur fara á reikninginn.", vec![("Hvað skuldarðu?", Go(1)), ("Bless.", Bye)]),
        (Who::Suit(0), _) => ("Þetta byrjaði á ofni. Það eru þrír vetur síðan. Ofninn bilaði í fyrra.", vec![("Farðu varlega.", Bye)]),
        (Who::Suit(_), 0) => ("Verkstæðið er opið. Viltu standa beint fyrir framan mig? Ég sé ekkert til hliðar.", vec![("Geturðu ekki farið úr þessu?", Go(1)), ("Bless.", Bye)]),
        (Who::Suit(_), _) => ("Jú. En þá telst brynjunni skilað, og skilagjaldið er hærra en leigan.", vec![("Farðu varlega.", Bye)]),
        (Who::Bot(_), 10) => (
            "RAFHLÖÐUR: 84%. RYKSÖFNUN: Í LÁGMARKI. LÍFSLÍKUR EIGANDA: ÓÁKVEÐNAR. GÓÐAN DAG.",
            vec![("Bíddu hér.", Wait), ("Farðu heim í kjallarann.", GoHome), ("Höldum áfram.", Bye)],
        ),
        (Who::Bot(_), _) => ("Í BIÐSTÖÐU. VINSAMLEGAST GEFIÐ FYRIRMÆLI.", vec![("Komdu með mér.", Join), ("Farðu heim í kjallarann.", GoHome), ("Bíddu áfram.", Bye)]),
        (Who::Settler(n), 0) => {
            let (hello, ask) = SETTLERS[n as usize / 3 % SETTLERS.len()].0;
            (hello, vec![(ask, Go(1)), ("Bless.", Bye)])
        }
        (Who::Settler(n), _) => (SETTLERS[n as usize / 3 % SETTLERS.len()].1, vec![("Farðu varlega.", Bye)]),
        (Who::Una, _) => (
            "Ljós, undir vatninu, á leið fyrir nesið. Stundvís eins og ferja. Og eina nóttina stoppuðu allir draugarnir í Hlíðunum og sneru að flugvellinum í klukkutíma. Eins og þeir væru að hlusta á predikun.",
            vec![("Ég læt þig í friði.", Bye)],
        ),
    }
}

/// The fifth record can be settled twice, but counts once.
fn record(pl: &mut Player, log: &mut Log, first: bool) {
    if first {
        log.say(format!("VERKEFNI LOKIÐ: Fimmta platan. +{} reynsla", pl.worth(QUEST)));
        pl.learn(QUEST, log);
    }
}

/// Apply a dialogue choice.
pub fn choose(act: Act, who: Who, q: &mut Quest, m: &mut Machine, rig: &mut Rig, pl: &mut Player, log: &mut Log) -> Mode {
    match act {
        Act::Go(n) => return Mode::Talk(who, n),
        Act::Bye => {}
        Act::Accept => {
            *q = Quest::GetController;
            log.say("NÝTT VERKEFNI: Heitt vatn");
        }
        Act::HandOver => {
            pl.bag.take(Item::PumpController, 1);
            for (i, n) in [(Item::Rifle, 1), (Item::RifleAmmo, 20), (Item::ArmourPlate, 1), (Item::MedKit, 2)] {
                pl.bag.add(i, n);
                log.say(format!("Bætt við: {} ({n})", i.def().name));
            }
            *q = Quest::Done;
            log.say(format!("VERKEFNI LOKIÐ: Heitt vatn. +{} reynsla", pl.worth(QUEST)));
            pl.learn(QUEST, log);
            return Mode::Talk(who, 0);
        }
        Act::Seek => {
            if *m == Machine::Unmet {
                *m = Machine::Seeking;
                log.say("NÝTT VERKEFNI: Morguninn áður");
            }
            if all_parts(&pl.bag) {
                return Mode::Talk(who, 0);
            }
        }
        Act::Launch => {
            PARTS.iter().for_each(|(i, _)| _ = pl.bag.take(*i, 1));
            *m = Machine::Gone;
            rig.t = Some(0.0);
            log.say(format!("VERKEFNI LOKIÐ: Morguninn áður. +{} reynsla", pl.worth(QUEST)));
            pl.learn(QUEST, log);
            log.say("Ísleifur: Farðu frá. Lengra. Og takk.");
        }
        Act::WantRecord => {
            pl.marks.insert(Mark::Record);
            log.say("SEKT FELLD NIÐUR: 565.750 kr.");
            log.say("NÝTT VERKEFNI: Fimmta platan");
        }
        Act::Play => {
            pl.bag.take(Item::Record, 1);
            let first = !pl.marks.remove(&Mark::Dance);
            pl.marks.insert(Mark::Played);
            record(pl, log, first);
        }
        Act::Dance | Act::Shelve => {
            if matches!(act, Act::Shelve) {
                pl.bag.take(Item::Record, 1);
            }
            let first = pl.marks.insert(Mark::Dance);
            record(pl, log, first);
        }
        Act::TellOtto => {
            pl.marks.insert(Mark::Third);
            pl.bag.add(Item::RadFlush, 2);
            log.say("Bætt við: Geislaskol (2)");
            return Mode::Talk(who, 5);
        }
        Act::Heal => {
            pl.hp = pl.max_hp();
            pl.limbs = [0.0; 3];
            log.say("Búið er um sárin.");
        }
        Act::Trade => return Mode::Trade(who),
        Act::Join => {
            pl.call(who, true);
            if !who.is_bot() {
                log.say("Hekla: Jæja þá. En ef við mætum gömlu félögunum mínum skýtur þú fyrst.");
            }
        }
        Act::Wait => pl.call(who, false),
        Act::GoHome => pl.send_home(who),
        Act::Wean => {
            log.say(if pl.hooked.is_empty() { "Þú ert ekki háð neinu lyfi." } else { "Löngunin er horfin." });
            pl.hooked.clear();
        }
        Act::Courier => {
            pl.marks.insert(Mark::Courier);
            pl.bag.add(Item::Cocaine, 3);
            log.say("Bætt við: Kókaín (3)");
            log.say("NÝTT VERKEFNI: Heimsending");
        }
        Act::Deliver => {
            if let Some(r) = ROUND.iter().find(|r| r.0 == who) && pl.bag.take(Item::Cocaine, 1) {
                pl.marks.insert(r.1);
                return Mode::Talk(who, THANKS);
            }
        }
        Act::Collect => {
            pl.marks.insert(Mark::Paid);
            pl.bag.add(Item::Krona, 150);
            log.say("Bætt við: Krónur (150)");
            log.say(format!("VERKEFNI LOKIÐ: Heimsending. +{} reynsla", pl.worth(QUEST)));
            pl.learn(QUEST, log);
            return Mode::Talk(who, 0);
        }
        Act::Decontaminate => {
            if pl.bag.take(Item::RadFlush, 1) {
                pl.rads = 0.0;
                log.say("Geislunin er horfin.");
            } else {
                log.say("Þú átt ekkert geislaskol.");
            }
        }
    }
    Mode::Play
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packages_are_counted() {
        let (mut pl, mut log) = (Player::new(&crate::world::make().0), Log::default());
        let (mut q, mut m, mut rig) = (Quest::default(), Machine::default(), Rig::default());
        let offers = |pl: &Player, who| matches!(line(who, 0, Quest::FindHill, Machine::Unmet, &pl.marks, &pl.bag).1[0].1, Act::Deliver);
        assert!(!offers(&pl, Who::Sigrun));
        choose(Act::Courier, Who::Lulli, &mut q, &mut m, &mut rig, &mut pl, &mut log);
        assert!(goals(q, m, &pl.marks, &pl.bag).len() == 4 && !offers(&pl, Who::Settler(1)));
        for (n, (who, ..)) in ROUND.into_iter().enumerate() {
            assert!(offers(&pl, who));
            choose(Act::Deliver, who, &mut q, &mut m, &mut rig, &mut pl, &mut log);
            assert!(!offers(&pl, who) && pl.bag.count(Item::Cocaine) == 2 - n as u32);
        }
        assert!(matches!(line(Who::Lulli, 0, q, m, &pl.marks, &pl.bag).1[0].1, Act::Collect));
        // Nobody is left to pay you.
        let paid = pl.marks.clone();
        pl.fell(crate::npc::Kind::Survivor(Who::Lulli), &mut log);
        assert!(!delivering(&pl.marks) && goals(q, m, &pl.marks, &pl.bag).len() == 1);
        pl.marks = paid;
        choose(Act::Collect, Who::Lulli, &mut q, &mut m, &mut rig, &mut pl, &mut log);
        assert!(pl.bag.count(Item::Krona) == 150 && !delivering(&pl.marks));
    }
    #[test]
    fn every_dialogue_can_end() {
        use Mark::*;
        let mut bag = Bag::default();
        bag.add(Item::Record, 1);
        for who in [Who::Sigrun, Who::Bjarki, Who::Una, Who::Stella, Who::Gunnar, Who::Ragna, Who::Otto, Who::Disa, Who::Kari, Who::Isleifur, Who::Marteinn, Who::Halldor, Who::Hekla, Who::Thordis, Who::Lulli, Who::Geiri, Who::Suit(0), Who::Suit(1), Who::Bot(crate::robots::Bot::PLAIN)].into_iter().chain((0..30).map(Who::Settler)) {
            for (q, m, marks) in [(Quest::FindHill, Machine::Unmet, vec![]), (Quest::GetController, Machine::Seeking, vec![Record, Beside]), (Quest::Done, Machine::Gone, vec![Record, Played, Beside, Third]), (Quest::Done, Machine::Gone, vec![Record, Dance])] {
                let marks = Marks::from_iter(marks);
                let (mut seen, mut todo, mut ends) = (vec![], vec![0, 10, 20, THANKS], false);
                while let Some(n) = todo.pop() {
                    if seen.contains(&n) {
                        continue;
                    }
                    seen.push(n);
                    for (_, a) in line(who, n, q, m, &marks, &bag).1 {
                        match a {
                            Act::Go(n) => todo.push(n),
                            _ => ends = true,
                        }
                    }
                }
                assert!(ends, "{who:?} {q:?}");
            }
        }
    }
}
