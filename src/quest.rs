//! Conversations, errands and the things people remember afterwards.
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
    /// Sigrún knows where you came from.
    AtHill,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Go(u32),
    Bye,
    Arrive,
    Accept,
    HandOver,
    Laundry,
    Seek,
    Launch,
    Write,
    Heal,
    Decontaminate,
    WantRecord,
    Play,
    Dance,
    Shelve,
    TellOtto,
    Trade,
    Join,
    Wait,
    GoHome,
    Wean,
    Courier,
    Deliver,
    Refuse,
    Collect,
    CloseBooks,
    AskTeacher,
    AnswerGeiri,
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub enum Mark {
    Record,
    Played,
    Dance,
    Welcome,
    Beside,
    Third,
    Courier,
    Sigrun,
    Helgi,
    Geiri,
    Paid,
    LulliDead,
    /// The first hot water went to the wash instead of the floor.
    Laundry,
    /// Ísleifur has a message to leave under the kitchen table.
    UnderTable,
    /// Marteinn knows what became of the fifth record.
    Heard,
    /// The three old delivery marks still mean actual deliveries.
    NoSigrun,
    NoHelgi,
    NoGeiri,
    /// A question from an old pupil, and the answer he has received.
    Whale,
    Asked,
    Teacher,
    /// An errand finished without Lúlli.
    Closed,
}
pub type Marks = BTreeSet<Mark>;

#[derive(Default, PartialEq, Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub enum Machine {
    #[default]
    Unmet,
    Seeking,
    Gone,
}

pub const PARTS: [(Item, &str); 3] = [
    (Item::AtomClock, "Raunvísindastofnun"),
    (Item::RadioTube, "Loftskeytastöð"),
    (Item::MagnetCoil, "Barnaspítali Hringsins"),
];

fn all_parts(bag: &Bag) -> bool {
    PARTS.iter().all(|(i, _)| bag.count(*i) > 0)
}

struct Stop {
    who: Who,
    yes: Mark,
    no: Mark,
    task: &'static str,
    place: &'static str,
}

const ROUND: [Stop; 3] = [
    Stop {
        who: Who::Sigrun,
        yes: Mark::Sigrun,
        no: Mark::NoSigrun,
        task: "Talaðu við Sigrúnu í Hallgrímskirkju",
        place: "Hallgrímskirkja",
    },
    Stop {
        who: HELGI.0,
        yes: Mark::Helgi,
        no: Mark::NoHelgi,
        task: "Talaðu við Helga uppi á þaki við Laugaveg",
        place: ROOF,
    },
    Stop {
        who: Who::Geiri,
        yes: Mark::Geiri,
        no: Mark::NoGeiri,
        task: "Talaðu við Geira á bakvakt norðan við Hlemm",
        place: WATCH,
    },
];

impl Stop {
    fn settled(&self, marks: &Marks) -> bool {
        marks.contains(&self.yes) || marks.contains(&self.no)
    }
}

fn stop(who: Who) -> Option<&'static Stop> {
    ROUND.iter().find(|r| r.who == who)
}

fn waiting(marks: &Marks) -> u32 {
    ROUND.iter().filter(|r| !r.settled(marks)).count() as u32
}

fn delivered(marks: &Marks) -> u32 {
    ROUND.iter().filter(|r| marks.contains(&r.yes)).count() as u32
}

fn round_started(marks: &Marks) -> bool {
    marks.contains(&Mark::Courier)
}

fn delivering(marks: &Marks) -> bool {
    round_started(marks) && !marks.contains(&Mark::Paid) && !marks.contains(&Mark::Closed)
}

fn record_done(marks: &Marks) -> bool {
    marks.contains(&Mark::Played) || marks.contains(&Mark::Dance)
}

const HILL: &str = "Finndu út hver kveikir eldinn í Hallgrímskirkju";
const HEAT: &str = "Spurðu Sigrúnu um hitann í kirkjunni";
const PUMP: &str = "Finndu dælustýringu í Hörpu";
const BRING_PUMP: &str = "Farðu með dælustýringuna til Sigrúnar";
const BRING_PARTS: &str = "Farðu með hlutina til Ísleifs á Arnarhóli";
const DISC: &str = "Finndu plötu nr. 5 í Safnahúsinu";
const BRING_DISC: &str = "Farðu með plötuna til Marteins við Hljómskálann";
const PAY: &str = "Gerðu upp við Lúlla í apótekinu á Laugavegi";
const CLOSE: &str = "Segðu Sigrúnu í Hallgrímskirkju hvernig fór";

/// Each map destination is an existing named place, including Helgi's roof
/// and the post that is deliberately some way off Hlemmur.
pub fn goals(q: Quest, m: Machine, marks: &Marks, bag: &Bag) -> Vec<(String, &'static str)> {
    let mut to = vec![];
    match q {
        Quest::FindHill => to.push((HILL.into(), "Hallgrímskirkja")),
        Quest::AtHill => to.push((HEAT.into(), "Hallgrímskirkja")),
        Quest::GetController if bag.count(Item::PumpController) > 0 => {
            to.push((BRING_PUMP.into(), "Hallgrímskirkja"));
        }
        Quest::GetController => to.push((PUMP.into(), "Harpa")),
        Quest::Done => {}
    }
    if m == Machine::Seeking {
        if all_parts(bag) {
            to.push((BRING_PARTS.into(), "Arnarhóll"));
        } else {
            to.extend(PARTS.iter().filter(|(i, _)| bag.count(*i) == 0).map(|(i, at)| (format!("{}: {at}", i.def().name), *at)));
        }
    }
    if marks.contains(&Mark::Record) && !record_done(marks) {
        to.push(if bag.count(Item::Record) > 0 {
            (BRING_DISC.into(), "Hljómskálinn")
        } else {
            (DISC.into(), "Safnahúsið")
        });
    }
    if delivering(marks) {
        to.extend(ROUND.iter().filter(|r| !r.settled(marks)).map(|r| (r.task.into(), r.place)));
        if waiting(marks) == 0 {
            to.push(if marks.contains(&Mark::LulliDead) {
                (CLOSE.into(), "Hallgrímskirkja")
            } else {
                (PAY.into(), "Laugavegur")
            });
        }
    }
    to
}

pub fn journal(q: Quest, m: Machine, marks: &Marks, bag: &Bag) -> String {
    let has = |i| bag.count(i) > 0;
    let mut s = String::new();
    let mut done = Vec::new();
    let step = |s: &mut String, text: &str, finished: bool| {
        *s += &format!("  [{}] {text}\n", if finished { "x" } else { " " });
    };

    if q == Quest::FindHill {
        s += "LJÓSIÐ Á HÆÐINNI\n";
        step(&mut s, HILL, false);
        s += "\n";
    } else {
        done.push("Ljósið á hæðinni");
        if q == Quest::Done {
            done.push(if marks.contains(&Mark::Laundry) {
                "Heitt vatn: Hreint í rúmunum"
            } else {
                "Heitt vatn: Hlýtt í kirkjunni"
            });
        } else {
            s += "HEITT VATN\n";
            if q == Quest::AtHill {
                step(&mut s, HEAT, false);
            } else {
                step(&mut s, PUMP, has(Item::PumpController));
                step(&mut s, BRING_PUMP, false);
            }
            s += "\n";
        }
    }
    match m {
        Machine::Seeking => {
            s += "MORGUNINN ÁÐUR\n";
            for (i, at) in PARTS {
                step(&mut s, &format!("{}: {at}", i.def().name), has(i));
            }
            step(&mut s, BRING_PARTS, false);
            s += "\n";
        }
        Machine::Gone => done.push(if marks.contains(&Mark::UnderTable) {
            "Morguninn áður: Skilaboð undir borðplötunni"
        } else {
            "Morguninn áður"
        }),
        Machine::Unmet => {}
    }
    if record_done(marks) {
        done.push(if marks.contains(&Mark::Played) {
            "Fimmta platan: Flug 14"
        } else {
            "Fimmta platan: Ball við Tjörnina"
        });
    } else if marks.contains(&Mark::Record) {
        s += "FIMMTA PLATAN\n";
        step(&mut s, DISC, has(Item::Record));
        step(&mut s, BRING_DISC, false);
        s += "\n";
    }
    if delivering(marks) {
        s += "HEIMSENDING\n";
        if marks.contains(&Mark::LulliDead) {
            s += "  Lúlli er dáinn. Láttu fólkið hans vita.\n";
        } else {
            s += "  Lúlli borgar 50 kr. fyrir hverja afhendingu.\n";
        }
        for r in &ROUND {
            let text = if marks.contains(&r.yes) {
                format!("{}: fékk sendinguna", r.who.name().split(',').next().unwrap_or(""))
            } else if marks.contains(&r.no) {
                format!("{}: engin sending", r.who.name().split(',').next().unwrap_or(""))
            } else {
                r.task.into()
            };
            step(&mut s, &text, r.settled(marks));
        }
        step(&mut s, if marks.contains(&Mark::LulliDead) { CLOSE } else { PAY }, false);
        s += "\n";
    } else if marks.contains(&Mark::Paid) {
        done.push("Heimsending: Gert upp við Lúlla");
    } else if marks.contains(&Mark::Closed) {
        done.push("Heimsending: Síðasta ferðin");
    }
    if !done.is_empty() {
        s += "LOKIÐ\n";
        for title in done {
            s += &format!("  {title}\n");
        }
    }
    s
}

type Reply = (&'static str, Act);
type Line = (&'static str, Vec<Reply>);

const FAREWELL: Reply = ("Bless.", Act::Bye);
const BACK: Reply = ("Mig langaði að spyrja um annað.", Act::Go(0));
const OFFER: u32 = 30;
const THANKS: u32 = 31;
const REFUSED: u32 = 32;

/// A player can ask what a package is for before committing to anything.
/// This is also the way through the errand with an empty bag or a dead dealer.
fn package(who: Who, node: u32, marks: &Marks, bag: &Bag) -> Line {
    use Act::*;
    let dead = marks.contains(&Mark::LulliDead);
    let helgi = who == HELGI.0;
    if node == THANKS {
        let s = match who {
            Who::Sigrun => "Ég ætlaði nú að segja þér að þetta væri í síðasta sinn. En það sagði ég líka við Lúlla síðast. Þetta fer ekki lengra, er það?",
            Who::Geiri => "Ég ætla bara að hafa þetta í vasanum. Svo sé ég til í nótt hvort ég þarf á því að halda. Mér líður strax betur að vita af því þarna.",
            _ => "Þakka þér fyrir. Heyrðu, ekki fara alveg strax. Ég ætla að stinga þessu í vasann. Það gengur betur ef einhver horfir á mig gera það.",
        };
        let reply = match who {
            Who::Sigrun => "Nei. Ég segi engum frá þessu.",
            Who::Geiri => "Má ég standa hérna hjá þér smástund?",
            _ => "Ég skal bíða.",
        };
        return (s, vec![(reply, Go(33)), ("Ég þarf að fara.", Bye)]);
    }
    if node == 33 {
        return match who {
            Who::Sigrun => ("Veistu hvað ég sakna mest úr kennslunni? Að ganga á milli borðanna þegar allir voru að skrifa. Maður heyrði á blýöntunum hverjir voru í vandræðum.", vec![BACK, FAREWELL]),
            Who::Geiri => ("Já, já. Þú getur alveg slakað á. Þeir sjá ekki hingað af Hlemmi. Ég valdi mér þennan stað sjálfur.", vec![BACK, FAREWELL]),
            _ => ("Jæja. Komið í vasann. Sérðu hvað er langt niður á götu? Stundum finnst mér ég vera að detta alla þessa leið. Líka þegar ég ligg.", vec![BACK, FAREWELL]),
        };
    }
    if node == REFUSED {
        return match who {
            Who::Sigrun if dead => ("Æ, Lúlli minn. Hann kom alltaf með skiptimyntina í sérstöku umslagi. Skrifaði nafnið mitt utan á þótt hann rétti mér það sjálfur. Jæja. Ég verð víst að fá einhvern til að leysa mig af.", vec![BACK, FAREWELL]),
            Who::Sigrun => ("Þú ert nú meiri frekjan. Ég er sextíu og átta ára. Ég gat alveg ráðið þessu sjálf í gær. Jæja, þá verð ég víst að biðja Bjarka að taka eina nótt í viku. Hann er reyndar búinn að bjóðast til þess.", vec![BACK, FAREWELL]),
            Who::Geiri if dead => ("Dauður? Ég átti inni hjá honum. Nei, andskotinn, þetta átti ekki að vera það fyrsta sem ég segði.", vec![BACK, FAREWELL]),
            Who::Geiri => ("Þú treystir mér ekki fyrir þessu. Nei, ætli ég hefði gert það í þínum sporum.", vec![BACK, FAREWELL]),
            _ if dead => ("Ég var að vona að hann hefði bara gleymt mér. Ég get svo sem farið niður og sofið hjá hinum. Þau eru búin að bjóða mér það oft og mörgum sinnum.", vec![BACK, FAREWELL]),
            _ => ("Gott. Þá er það ákveðið. Ef ég kalla á eftir þér skaltu ekki koma upp aftur. Það er þetta sem ég segi núna sem ég meina.", vec![BACK, FAREWELL]),
        };
    }
    let s = match who {
        Who::Sigrun if dead => "Lúlli dáinn? Ég var einmitt að hugsa um að senda eftir honum. Ég átti inni hjá honum einn skammt. Það er komið að mér að vaka í nótt.",
        Who::Sigrun => "Já, ég pantaði þetta. Það er ég sem kveiki eldinn á kvöldin. Í fyrra sofnaði ég frá honum og þegar ég vaknaði sást ekki út úr augum fyrir reyk. Síðan hef ég ekki þorað að taka næturvaktina án þess að eiga þetta til.",
        Who::Geiri if dead => "Hver í fjandanum á þá að... Nei, bíddu. Var hann einn þegar hann dó? Hafði hann nokkurn hjá sér?",
        Who::Geiri => "Já, þetta er handa mér. Á þriðju nótt án svefns fer ég að sjá fólk á götunni sem er ekki þar. Ég var búinn að skjóta þremur skotum í úlpu á snúru þegar mér var bent á að tala við Lúlla.",
        _ if dead => "Dáinn? Ég skuldaði honum fyrir síðustu tvö skiptin. Hann sagði að ég mætti borga næst þegar ég ætti leið niður á Laugaveg. Við vissum nú báðir hvað það þýddi.",
        _ => "Æ, nei. Ég var búinn að ákveða að ef hann kæmi ekki í dag þá skyldi ég hætta. Svo kemur þú. Mig langar að biðja þig að fara aftur með þetta. Mig langar líka alveg óskaplega í skammtinn minn.",
    };
    let mut a = vec![];
    if bag.count(Item::Cocaine) > 0 {
        a.push(("Hérna. Þú ræður. (Afhenda einn skammt af kókaíni.)", Deliver));
    }
    a.push((if dead {
        "Það kemur ekki meira frá honum."
    } else if helgi {
        "Ég fer aftur með hann til Lúlla."
    } else {
        "Nei. Ég læt þig ekki fá þetta."
    }, Refuse));
    a.push(("Ég ætla að hugsa málið.", Bye));
    (s, a)
}

/// Pure: neither seeing a line nor moving the cursor changes anyone's mind.
pub fn line(who: Who, node: u32, q: Quest, m: Machine, marks: &Marks, bag: &Bag) -> Line {
    if (OFFER..=33).contains(&node) && stop(who).is_some() {
        return package(who, node, marks, bag);
    }
    let (s, mut a) = script(who, node, q, m, marks, bag);
    if node == 0 && delivering(marks) {
        if let Some(r) = stop(who) && !r.settled(marks) {
            let text = if marks.contains(&Mark::LulliDead) {
                "Ég þarf að segja þér frá Lúlla. Hann er dáinn."
            } else {
                "Ég kem á vegum Lúlla í apótekinu."
            };
            a.insert(0, (text, Act::Go(OFFER)));
        } else if who == Who::Sigrun && waiting(marks) == 0 && marks.contains(&Mark::LulliDead) {
            a.insert(0, ("Ég hef talað við alla sem áttu von á Lúlla.", Act::Go(35)));
        }
    }
    (s, a)
}

fn sigrun(node: u32, q: Quest, marks: &Marks, bag: &Bag) -> Line {
    use Act::*;
    let has = |m| marks.contains(&m);
    match node {
        0 => match q {
            Quest::FindHill => (
                "Komdu aðeins nær. Það er græn ló á öxlinni á þér. Ég þekki þessi teppi. Við fengum þau líka í skólann þegar verið var að útbúa skýlin. Hvaðan kemurðu?",
                vec![("Úr skýlinu undir Landakoti.", Go(1)), ("Ég sá eldinn hjá ykkur.", Go(2)), ("Ég kem aftur.", Bye)],
            ),
            Quest::AtHill => (
                "Þú mátt auðvitað vera hérna. Það þarf ekkert að sækja um það. En ég get ekki lofað þér hita í allan vetur. Sérðu hvað er langt á milli bekkjanna? Þarna voru tvær raðir í viðbót í haust.",
                vec![("Hvað varð um hitann?", Go(4)), ("Af hverju kveikirðu eld á hverju kvöldi?", Go(2)), ("Mig langar að spyrja þig um svolítið.", Go(12)), ("Ég ætla að líta í kringum mig.", Bye)],
            ),
            Quest::GetController if bag.count(Item::PumpController) > 0 => (
                "Æ, má ég sjá? Já, þessi passar í skápinn hjá dælunni. Og þarna er meira að segja skriftin hans Gunnars. Hann sá um viðhaldið í Hörpu í gamla daga.",
                vec![("Hér er stýringin. Hvernig prófum við þetta?", Go(9)), ("Ég þarf aðeins að skreppa frá.", Bye)],
            ),
            Quest::GetController => (
                "Ég var að telja bekkina. Við eigum hita fram í miðjan febrúar. Kannski út mánuðinn ef ég get vanið Gunnar á að fara í peysu.",
                vec![("Hvar finn ég stýringuna aftur?", Go(5)), ("Hvernig kemst ég fram hjá vörðunum?", Go(6)), ("Ég þarf að spyrja þig um svolítið.", Go(12)), ("Ég skal halda áfram að leita.", Bye)],
            ),
            Quest::Done if has(Mark::Laundry) => (
                "Það er langt síðan ég þurfti síðast að segja þetta við nokkurn mann. Passaðu að stíga ekki á hreinan þvottinn. Það er orðið fullt á bekkjunum.",
                vec![("Hvernig gengur með hitann?", Go(11)), ("Má ég tala við þig um svolítið?", Go(12)), ("Ég skal passa mig.", Bye)],
            ),
            Quest::Done => (
                "Gunnar kom inn á sokkaleistunum í morgun. Gekk alla leið upp að altari og til baka, sótti svo skóna sína og fór út að vinna. Hann hefur ekki sagt orð um hitann.",
                vec![("Hvernig svaf fólkið?", Go(11)), ("Má ég tala við þig um svolítið?", Go(12)), ("Ég kem seinna.", Bye)],
            ),
        },
        1 => (
            "Undir Landakoti? Guð minn góður. Bjarki! Nei, bíddu, ég skal ekki kalla á hann strax. Hvað er margt fólk eftir þarna niðri? Geta allir gengið?",
            vec![("Enginn. Síðustu sjö árin var það bara ég.", Go(3)), ("Getum við talað saman seinna?", Bye)],
        ),
        2 => (
            "Fyrsta kvöldið kveiktum við í púltinu svo fólk sæi neðan úr bæ að það væri einhver hér. Daginn eftir kom heil fjölskylda. Seinna gat liðið ár milli þess að við fengjum gest. Nú er langt síðan nokkur kom hingað út af eldinum.",
            if q == Quest::FindHill {
                vec![("Ég sá hann frá Landakoti. Ég bjó í skýlinu þar.", Go(1)), ("Takk fyrir að hafa kveikt hann.", Bye)]
            } else {
                vec![BACK, ("Það sást alla leið vestur. Á hverju kvöldi.", Bye)]
            },
        ),
        3 => (
            "Sjö ár. Og ég byrja á því að öskra. Fyrirgefðu. Við skulum bara tala svona lágt til að byrja með. Hvað voruð þið mörg þegar þið fóruð niður?",
            vec![("Sextíu og eitt. Sextíu rúm. Ég svaf undir borðinu.", Arrive), ("Ég á erfitt með að tala um þetta. Seinna.", Bye)],
        ),
        4 => (
            "Við sitjum hérna ofan á sjóðheitu vatni. Dælan er í lagi en stýringin brann yfir. Gunnar segir að það sé önnur alveg eins í Hörpu. Hann kann að tengja hana ef við náum í hana.",
            vec![("Af hverju sækið þið hana ekki?", Go(5)), ("Ég get útvegað hana.", Accept), ("Ég ætla að hugsa málið.", Bye)],
        ),
        5 => (
            "Það eru varðvélmenni niðri í Hörpu. Eitt þeirra skaut Gunnar í gegnum báða kálfana með einu skoti. Hann er svo hjólbeinóttur að við trúðum þessu ekki fyrr en hann sýndi okkur götin. Stýringin er þarna enn.",
            if q == Quest::AtHill {
                vec![("Er hægt að komast inn án þess að skjóta?", Go(6)), ("Ég skal sækja stýringuna.", Accept), ("Ég lofa engu.", Bye)]
            } else {
                vec![("Hvernig kemst ég inn?", Go(6)), ("Ég finn hana.", Bye)]
            },
        ),
        6 => {
            let hint = if has(Mark::Welcome) {
                "Þau hleyptu þér inn? Þá var það rétt hjá Dísu. Ég skulda henni afsökunarbeiðni. Og tvo poka af rófum."
            } else if bag.count(Item::Ticket) > 0 {
                "Þú ert með boðsmiða! Hafðu hann á þér og gakktu að þeim með tómar hendur. Og láttu vopnin alveg eiga sig þar til þú ert úti aftur."
            } else {
                "Dísa í Skroti segir að þau hleypi inn fólki með boðsmiða. Miðarnir lágu frammi í Þjóðleikhúsinu. Þú mátt víst ekkert hafa í höndunum. Ekki einu sinni kúbein."
            };
            if q == Quest::AtHill {
                (hint, vec![("Ég skal gera tilraun.", Accept), ("Ég þarf að undirbúa mig.", Bye)])
            } else {
                (hint, vec![BACK, ("Takk fyrir þetta.", Bye)])
            }
        }
        7 => (
            "Ég var með þriðja bekk. Við skriðum undir borðin eins og við höfðum æft. Svo kom höggbylgjan og borðin fóru öll í eina hrúgu út í horn. Ég var lengi að greiða stelpunum á eftir. Það var svo mikið gler í hárinu á þeim.",
            vec![("Hvar lenti sprengjan?", Go(8)), ("Ég held ég þurfi ekki að heyra meira.", Bye)],
        ),
        8 => (
            "Á flugvellinum. Ein sprengja. Fimmtán kílótonn, segir Bjarki. Ég veit ekki hvað ég á að gera við þá tölu. Ég veit að þegar við komum upp úr kjallaranum sáum við sjóinn. Daginn áður hafði heil húsaröð verið fyrir.",
            vec![BACK, ("Takk, Sigrún.", Bye)],
        ),
        9 => (
            "Við þurfum að fylla hægt á kerfið. Fyrsta sólarhringinn getum við annaðhvort hitað gólfið hér frammi eða hleypt vatni inn til Bjarka svo hann geti loksins soðið þvottinn. Má ég láta þig um að velja? Ég er búin að rífast við sjálfa mig um þetta í allan vetur.",
            vec![("Byrjum á gólfinu. Fólkið þarf að geta sofið.", HandOver), ("Bjarki fær vatnið fyrst. Sjóðum þvottinn.", Laundry), ("Bíddu aðeins með að tengja hana.", Bye)],
        ),
        10 => (
            if has(Mark::Laundry) {
                "Þarna kom vatnið. Bjarki stendur og hágrætur ofan í bala fullan af lökum. Ég ætla að leyfa honum það. Heyrðu, ég var búin að ákveða að þú skyldir fá riffilinn hans pabba. Hérna eru skot og sitt lítið af hverju sem gæti komið þér að gagni."
            } else {
                "Bíddu. Stattu þarna rétt aðeins lengur. Finnurðu ylinn í gegnum skósólana? Ég ætla að kalla á alla sem eru úti. En fyrst skaltu fá riffilinn hans pabba. Og skot. Og hérna, ég tók líka til dálítið annað handa þér."
            },
            vec![("Mig vantar eiginlega bara svefnstað.", Go(13)), ("Haltu áfram að kveikja eldinn, Sigrún.", Go(14)), ("Takk fyrir mig.", Bye)],
        ),
        11 => (
            if has(Mark::Laundry) {
                "Það er farið að volgna hérna frammi líka. Í gærkvöldi fór fólk að sofa í hreinum rúmfötum og fannst það svo merkilegt að það lá vakandi langt fram á nótt að tala um það."
            } else {
                "Við lögðumst öll á gólfið og vorum sofnuð fyrir myrkur. Þegar ég vaknaði um miðja nótt lá einhver á hendinni á mér. Ég man ekki hvenær ég hafði síðast vaknað við það."
            },
            vec![("Hvar á ég að sofa?", Go(13)), ("Hvað með eldinn?", Go(14)), FAREWELL],
        ),
        12 => {
            let mut a = vec![("Manstu eftir deginum þegar sprengjan féll?", Go(7))];
            if has(Mark::Whale) {
                a.push(("Manstu eftir Geira? Hann orti um hval.", Go(15)));
            }
            if has(Mark::Sigrun) || has(Mark::NoSigrun) {
                a.push(("Hvernig gengur að vaka?", Go(16)));
            }
            a.push(("Af hverju kveikið þið eld á hverju kvöldi?", Go(2)));
            a.push(FAREWELL);
            ("Já. Ég er að hlusta.", a)
        }
        13 => (
            "Ég var að hugsa um þetta með eldhúsborðið. Ég ætlaði nú að segja að þú þyrftir aldrei framar að sofa undir borði. Svo fór ég að velta því fyrir mér hvar þú myndir helst vilja sofa ef þú fengir að ráða.",
            vec![("Undir borðinu. Svona fyrst um sinn.", Go(17)), ("Þar sem ég heyri í öðru fólki.", Go(18)), ("Ég ætla að sofa úti í nótt.", Bye)],
        ),
        14 => (
            "Já, auðvitað. Og nú get ég kveikt lítinn eld. Rétt svo að það sjáist að einhver sé heima.",
            vec![("Kannski kemur einhver á morgun.", Bye)],
        ),
        15 => (
            if has(Mark::Teacher) {
                "Já, og ég meinti það sem ég sagði. Hann má koma hingað. Ég ætla líka að láta hann skrifa þetta kvæði upp aftur. Það var alveg óþarfi að láta hvalinn drepast."
            } else {
                "Geiri litli. Hann lét hvalinn synda alla leið upp Elliðaárnar og stranda á fótboltavellinum. Segðu honum að hann megi koma. Hann verður bara að skilja byssuna eftir úti."
            },
            vec![BACK, ("Ég skal muna það.", Bye)],
        ),
        16 => (
            if has(Mark::NoSigrun) {
                "Bjarki er farinn að taka fimmtudagana. Fyrsta fimmtudaginn vakti ég nú samt til að sjá hvort hann stæði sig. Maður þarf víst að æfa sig í að fara að sofa."
            } else {
                "Það gengur prýðilega að halda sér vakandi. Hitt er verra að stundum er klukkan orðin ellefu að morgni þegar mér loksins tekst að sofna."
            },
            vec![BACK, ("Gættu að þér.", Bye)],
        ),
        17 => ("Gott. Þá veit ég það. Ég skal biðja fólk að vera ekki að sparka í borðfæturna þegar það er að borða.", vec![("Góða nótt, Sigrún.", Bye)]),
        18 => ("Þá skaltu leggja þig nálægt Gunnari. Hann malar í svefni. Í fyrrinótt útskýrði hann afskaplega vel fyrir mér hvernig maður á að planta út káli.", vec![("Góða nótt, Sigrún.", Bye)]),
        35 => (
            if delivered(marks) == 0 {
                "Við vorum þá þrjú að bíða eftir honum, hvert í sínu lagi. Veistu, stundum sat hann hjá mér í heilan klukkutíma. Hvernig í ósköpunum fór hann að því að hafa tíma fyrir okkur öll?"
            } else {
                "Þrjú nöfn. Hann kunni þau utan að og samt skrifaði hann þau niður í hvert skipti sem hann fór út. Ég spurði hann einu sinni hvers vegna. Nú, ef eitthvað kæmi fyrir hann þyrfti einhver að vita hvert hann hefði ætlað sér."
            },
            vec![("Þá er síðustu ferðinni lokið.", CloseBooks), ("Við tölum um þetta seinna.", Bye)],
        ),
        36 => (
            "Ég get ekki borgað þér fyrir ferðina. En veistu hvað? Ef þú skilar þér ekki heim eitthvert kvöldið skal ég fara að leita að þér. Segðu mér bara öðru hverju hvert þú ert að fara.",
            vec![BACK, ("Takk fyrir, Sigrún.", Bye)],
        ),
        _ => (
            "Sextíu og eitt. Ég ætla að muna það. Komdu nú inn fyrir. Þú mátt alveg bara sitja og hlusta á okkur. Það gerir ekkert til þótt þú segir ekki orð.",
            vec![("Það er ansi kalt hér inni.", Go(4)), ("Ég ætla að setjast aðeins.", Bye)],
        ),
    }
}

fn lulli(node: u32, marks: &Marks, bag: &Bag) -> Line {
    use Act::*;
    let shop = ("Sýndu mér hvað þú átt til.", Trade);
    match node {
        0 if marks.contains(&Mark::Paid) => (
            if delivered(marks) == 3 {
                "Öll þrjú spurðu hvort þú kæmir næst. Ég sagðist engu geta lofað. Maður gerir fólki einn greiða og áður en maður veit af er maður kominn á bakvakt."
            } else {
                "Það verður víst ekki meira úr þessum útburði hjá okkur. Það er allt í lagi. Ég kann ágætlega við þig sem viðskiptavin."
            },
            vec![shop, ("Hvernig varðstu lyfsali?", Go(1)), ("Ég kom bara við.", Bye)],
        ),
        0 if delivering(marks) && waiting(marks) == 0 => (
            match delivered(marks) {
                3 => "Þrír skammtar af þremur. Hundrað og fimmtíu krónur. Ég ætla ekki að spyrja hvort þau hafi verið ánægð. Yfirleitt brosir fólk þegar það sér mig koma. Það er hætt því þegar ég fer.",
                2 => "Tvær sendingar af þremur. Hundrað krónur. Ég tek við þriðja skammtinum ef þú ert enn með hann.",
                1 => "Einn skammtur. Fimmtíu krónur. Láttu mig fá það sem þú átt eftir. Ég skal tala við þau sem fengu ekkert.",
                _ => "Enginn fékk neitt? Jæja. Þá færð þú heldur ekkert. Ég tek við því sem eftir er og svo erum við kvitt.",
            },
            vec![("Gerum upp.", Collect), shop, ("Ég kem aftur.", Bye)],
        ),
        0 if delivering(marks) => (
            if bag.count(Item::Cocaine) < waiting(marks) {
                "Það vantar eitthvað upp á að skammtarnir dugi handa öllum. Þú getur keypt það sem á vantar. Eða bara sagt fólki að það fái ekkert. Ekki láta það sitja og bíða fram á nótt að óþörfu."
            } else {
                "Ég merki ekki við fyrr en þú segir mér hvernig fór. Fólk getur hætt við. Það má alveg hætta við þótt það sé búið að borga."
            },
            vec![("Hver átti að fá hvað?", Go(3)), shop, ("Ég held áfram.", Bye)],
        ),
        0 => (
            "Augnablik. Fjórtán, fimmtán, sextán. Jæja. Ef þú ert með lyfseðil máttu stinga honum á þig aftur. Ég þarf bara að vita hvað þú vilt fá og hvort þú eigir fyrir því.",
            vec![shop, ("Hvað varstu að telja?", Go(2)), ("Ertu lyfjafræðingur?", Go(1)), ("Ég þarf ekkert núna.", Bye)],
        ),
        1 => (
            "Ég var hérna um helgar. Tók á móti filmum í framköllun og var voðalega góður í að finna rétta litinn á varalit. Svo dó fólkið sem kunni hitt. Nú veit ég meira um lyf en mig langaði nokkurn tíma til að vita.",
            vec![("Hvað með fólkið sem verður háð þeim?", Go(4)), BACK, FAREWELL],
        ),
        2 => (
            "Skrefin frá afgreiðsluborðinu út á götu. Sextán. Í gær þurfti ég að setjast eftir tólf. Ég er með þrjár sendingar sem þurfa að komast til skila og mig vantar einhvern sem kemst ögn lengra en ég.",
            vec![("Hvað er í sendingunum?", Go(3)), ("Þú ættir að láta Bjarka líta á þig.", Go(5)), ("Gangi þér vel með þetta.", Bye)],
        ),
        3 => (
            "Kókaín. Einn skammtur á mann. Sigrún í Hallgrímskirkju, Helgi uppi á þaki austar á Laugaveginum og Geiri á bakvakt norðan við Hlemm. Geiri er Tollari. Komdu að honum að norðan. Hinir skjóta á allt sem hreyfist.",
            if delivering(marks) {
                vec![("Hvað ef einhver vill ekki fá sitt?", Go(6)), BACK, ("Ég man þetta.", Bye)]
            } else {
                vec![("Hvað fæ ég fyrir þetta?", Go(6)), ("Þú selur Tollara kókaín?", Go(4)), ("Nei, takk.", Bye)]
            },
        ),
        4 => (
            "Ég hef reynt að neita fólki um afgreiðslu. Svo kemur það til mín og spyr hvort ég viti hvað hafi verið í því sem það fékk annars staðar. Stundum er það Bjarki sem kemur og spyr.",
            vec![("Segðu mér frá sendingunum.", Go(3)), BACK, FAREWELL],
        ),
        5 => (
            "Hann leit á mig á þriðjudaginn. Vildi að ég legðist fyrir. Ég spurði hver ætti þá að afgreiða hann næsta þriðjudag. Við sættumst á að ég fengi mér stól.",
            vec![("Hvað á að fara með?", Go(3)), FAREWELL],
        ),
        6 => (
            "Fimmtíu krónur fyrir hvern skammt sem þú afhendir. Það sem gengur af kemurðu með til baka. Ég fer bara fram á eitt. Talaðu við öll þrjú. Mig langar að vita hvernig þau hafa það.",
            if delivering(marks) {
                vec![BACK, ("Allt í lagi.", Bye)]
            } else {
                vec![("Ég skal fara með þetta.", Courier), ("Ég læt þetta eiga sig.", Bye)]
            },
        ),
        _ => (
            if delivered(marks) == 3 {
                "Bíddu. Ég gleymdi að spyrja hvernig þau hefðu það. Nei, veistu, ég held ég láti mér nægja að vita að þau hafi öll þrjú komið til dyra."
            } else {
                "Veistu, stundum sit ég hérna með allt til reiðu og vona heitt og innilega að það komi enginn. Og svo verð ég voðalega móðgaður ef enginn kemur."
            },
            vec![shop, ("Vertu sæll, Lúlli.", Bye)],
        ),
    }
}

fn isleifur(node: u32, m: Machine, marks: &Marks, bag: &Bag) -> Line {
    use Act::*;
    match node {
        0 if m == Machine::Gone => ("Það er autt þar sem Ísleifur stóð.", vec![("Fara.", Bye)]),
        0 if m == Machine::Seeking && all_parts(bag) => (
            "Má ég sjá klukkuna? Já. Hún er þremur sekúndum á undan minni. Stórkostlegt. Ég er búinn að færa mína fram um þrjár sekúndur á hverjum morgni í ellefu ár og færa hana svo aftur fyrir svefninn. Nú get ég látið hana vera.",
            vec![("Hvað ætlarðu að gera þegar þú kemur þangað?", Go(4)), ("Þá skulum við koma þér af stað.", Go(5)), ("Ég vil bíða aðeins.", Bye)],
        ),
        0 if m == Machine::Seeking => (
            "Ég get sagt þér hvar hlutirnir eru. Ég get hins vegar ekki sagt þér hvenær þú finnur þá. Fólk gerir sér alveg stórlega of háar hugmyndir um hvað ég veit um framtíðina.",
            vec![("Hvar voru þeir aftur?", Go(3)), ("Hverju ætlarðu að breyta?", Go(4)), ("Ég læt þig vita.", Bye)],
        ),
        0 => (
            "Heyrðu, er þetta Arnarhóll? Já, auðvitað er þetta Arnarhóll. Ég þarf að venja mig á að spyrja fyrst hvaða dagur sé. Hvað er langt síðan sprengjan féll?",
            vec![("Þrjátíu og eitt ár.", Go(1)), ("Hvað ertu að smíða?", Go(1)), ("Ég ætla ekki að trufla þig.", Bye)],
        ),
        1 => (
            "Gott. Þá hef ég ekki farið ennþá. Að minnsta kosti ekki héðan. Ísleifur heiti ég. Þetta er tímavél. Ég er að vísu bara búinn að reikna út hvernig ég kemst aðra leiðina.",
            vec![("Hvert ferðu?", Go(2)), ("Er hún tilbúin?", Go(3)), ("Ég óska þér góðrar ferðar.", Bye)],
        ),
        2 => (
            "Ég ætla að vera hér á hólnum klukkan sjö að morgni dagsins áður en sprengjan fellur. Þá er rúmur sólarhringur til stefnu og símarnir virka enn. Ég ætla að hringja í Almannavarnir.",
            vec![("Heldurðu að einhver trúi þér?", Go(4)), ("Hvað vantar til að þú komist af stað?", Go(3)), FAREWELL],
        ),
        3 => (
            "Atómklukka úr Raunvísindastofnun. Sendilampi úr Loftskeytastöðinni. Segulspóla úr segulómtækinu á Barnaspítala Hringsins. Ég hef komist að öllum þremur húsunum. Vandinn er að ef ég dett þarna inni kemst ég ekki á fætur aftur hjálparlaust.",
            if m == Machine::Seeking {
                vec![BACK, ("Ég held áfram að leita.", Bye)]
            } else {
                vec![("Ég skal útvega þér þetta.", Seek), ("Hvert ætlarðu eiginlega að fara?", Go(2)), ("Ég ætla ekki að lofa því.", Bye)]
            },
        ),
        4 => {
            let mut a = vec![("Geturðu komið í veg fyrir árásina?", Go(6))];
            if m == Machine::Seeking && all_parts(bag) {
                a.push(("Ég er með allt sem þarf. Förum að þessu.", Go(5)));
            } else {
                a.push(("Hvað vantar í vélina?", Go(3)));
            }
            a.push(FAREWELL);
            ("Ég veit hver svarar í símann hjá Almannavörnum klukkan sjö þennan morgun. Ég þarf ekki nema mínútu til að sannfæra hann. Ég veit til dæmis hvar hann faldi giftingarhringinn sinn þegar hann ætlaði að skilja. Það var nefnilega ég sem var á vakt.", a)
        }
        5 => (
            "Eitt enn. Þú bjóst í skýlinu undir Landakoti, er það ekki? Ég á erindi þangað þennan morgun. Ég gæti skilið eftir skilaboð til þín. Veistu um einhvern stað þar sem engum öðrum dytti í hug að gá?",
            vec![("Á eldhúsborðinu. Neðan á borðplötunni.", Go(7)), ("Nei. Farðu og komdu fólkinu í skjól. (Ræsa)", Launch), ("Ég þarf að hugsa mig um.", Bye)],
        ),
        6 => (
            "Sennilega ekki. En ég get látið opna kjallarana. Komið fleirum niður áður en það skellur á. Maður þarf ekki endilega að bjarga allri Reykjavík. Það er ágætis dagsverk að bjarga einu stigahúsi.",
            if m == Machine::Seeking && all_parts(bag) {
                vec![("Þá skulum við láta á þetta reyna.", Go(5)), ("Hvað verður um okkur?", Go(8)), FAREWELL]
            } else {
                vec![("Hvað verður um okkur?", Go(8)), ("Hvað vantar í vélina?", Go(3)), FAREWELL]
            },
        ),
        7 => (
            "Neðan á borðplötuna. Já, ég er með blýant. Hvað á ég að skrifa?",
            vec![("Þú mátt fara upp. Það er enn fólk uppi. (Ræsa)", Write), ("Nei. Ég vil ráða því hvenær ég fer. (Ræsa)", Launch), ("Ekki fara strax.", Bye)],
        ),
        8 => (
            if marks.contains(&Mark::Played) {
                "Ég veit það ekki. Ætli við hefðum nokkurn tíma hist ef Flug 14 hefði fengið lendingarleyfi og dagurinn orðið eins og hver annar dagur? Kannski í strætó. Ég tók alltaf strætó."
            } else {
                "Það er einmitt dálítið sem ég á bágt með að átta mig á. Ef ég kem í veg fyrir að þú þurfir nokkurn tíma að skríða upp úr skýlinu að leita að fólki, hver kemur þá hingað á hólinn með klukkuna mína?"
            },
            vec![BACK, ("Ég skil.", Bye)],
        ),
        _ => ("Ég ætla að standa hérna alveg grafkyrr á meðan þú hugsar málið.", vec![BACK, FAREWELL]),
    }
}

fn marteinn(node: u32, marks: &Marks, bag: &Bag) -> Line {
    use Act::*;
    let has = |m| marks.contains(&m);
    let found = bag.count(Item::Record) > 0;
    match node {
        0 if has(Mark::Played) => (
            "Það er dálítil þögn þegar hann er búinn að tala. Fólk heldur að platan sé búin og fer að spjalla saman. Svo fer hann aftur að tala um skyggnið og þá þagna allir í miðri setningu.",
            vec![("Hvernig er að hlusta á þetta daginn út og inn?", Go(9)), ("Hvernig endaði danskennslan?", Go(10)), ("Ég ætla að hlusta aðeins.", Bye)],
        ),
        0 if has(Mark::Dance) => {
            let mut a = vec![("Hvernig endaði danskennslan?", Go(10))];
            if found && !has(Mark::Heard) {
                a.push(("Ég laug að þér. Platan er heil. Viltu sjá?", Go(5)));
            }
            a.push(("Ég ætla að hlusta aðeins.", Bye));
            ("Sjáðu til fótanna á fólki sem gengur hérna fram hjá. Fyrst gengur hver eins og honum sýnist. Þegar það er komið út að horninu ganga allir í takt.", a)
        }
        0 if has(Mark::Record) && found => (
            "Jæja? Fannstu hana? Ég ætla að biðja þig um svolítið barnalegt ef hún fannst. Má ég loka augunum á meðan þú setur hana á?",
            vec![("Við skulum líta á hana fyrst.", Go(5)), ("Hún var brotin. Spilaðu bara danslagið.", Dance), ("Ég kem aftur með hana.", Bye)],
        ),
        0 if has(Mark::Record) => (
            "Ég æfði mig í að kynna þig í morgun. „Og nú er mér sérstök ánægja að bjóða til okkar, alla leið vestan úr Landakoti...“ Þá rann upp fyrir mér að ég veit ekki hvað þú heitir.",
            vec![("Hvar var platan aftur?", Go(4)), ("Hvað var á henni?", Go(3)), ("Við geymum kynninguna.", Bye)],
        ),
        0 => (
            "Má ég sjá þig stíga eitt skref til hliðar? Og saman. Og aftur til hliðar. Nei, hægri fótinn fyrst.",
            vec![("Þinn hægri eða minn?", Go(1)), ("Ég kann þetta. Þetta er á fjórðu plötunni.", Go(1)), ("Ertu að halda dansleik?", Go(2)), ("Ég dansa ekki.", Bye)],
        ),
        1 => (
            "Þinn hægri, auðvitað. Ég ruglaðist á þessu þegar við tókum plötuna upp. Það varð að stoppa og byrja upp á nýtt. Bíddu nú við. Ég lánaði aldrei út nema eitt einasta eintak af þessum ósköpum. Hvar í veröldinni hefurðu heyrt þetta?",
            vec![("Undir Landakoti. Á hverjum einasta degi.", Go(3)), ("Þú ert þá röddin á plötunum?", Go(2)), FAREWELL],
        ),
        2 => (
            "Ég rak plötubúð og kenndi samkvæmisdansa á kvöldin. Nú á ég grammófón, einn stól og nógu stórt gjallarhorn til að halda ball fyrir allan Vesturbæinn. Það vantar bara almennilega plötu.",
            vec![("Ég hlustaði á þig kenna dans undir Landakoti.", Go(3)), ("Hvað áttu til að spila?", Go(11)), FAREWELL],
        ),
        3 => (
            "Landakot! Þá get ég loksins strikað yfir þennan reikning. En segðu mér nú eitt. Þið fenguð bara kennsluplöturnar fjórar. Ég er alltaf að telja ofan í tónlistina og stöðva hana á versta stað. Hvernig í ósköpunum fóruð þið að því að dansa án þeirrar fimmtu?",
            vec![("Við töldum bara sjálf.", Go(4)), ("Síðustu sjö árin dansaði ég við eldhúsborðið.", Go(12)), ("Það var til fimmta plata?", Go(4)), ("Ég ætla aðeins að ná áttum.", Bye)],
        ),
        4 => (
            "Fimmta platan var upptaka af alvöruballi. Enginn að kenna. Bara hljómsveitin og allt þetta fólk. Það var rispa í henni svo ég fór með hana í viðgerð í Safnahúsið. Ætli hún liggi þar ekki enn. Það er stór fimma utan á henni.",
            if has(Mark::Record) {
                vec![BACK, ("Ég skal halda áfram að leita.", Bye)]
            } else {
                vec![(if found { "Ég held að ég sé með hana hérna." } else { "Ég skal leita að henni fyrir þig." }, WantRecord), ("Hvað gerum við ef hún finnst ekki?", Go(11)), ("Kannski seinna.", Bye)]
            },
        ),
        5 => (
            "Það er búið að strika yfir nafnið mitt. Hér stendur FLUGTURNINN. Og dagsetningin... Æ. Tökum gjallarhornið úr sambandi. Ég vil nú fá að heyra hvað er á henni áður en allur bærinn fær að heyra það.",
            vec![("Settu nálina varlega niður.", Go(6)), ("Ég vil ekki hlusta núna.", Bye)],
        ),
        6 => (
            "„Flug fjórtán, þú ert næst inn. Vindur hægur, skyggni gott. Þetta er fallegur dagur. Flug fjórtán, bíddu aðeins.“ Svo heyrist bara þetta lága suð. Ég er alltaf að bíða eftir að hann segi eitthvað meira.",
            vec![("Var þetta síðasta morguninn?", Go(7)), ("Slökktu aðeins.", Go(8)), ("Ég þarf smástund.", Bye)],
        ),
        7 => (
            "Já. Ég man hvað mér sveið að þurfa að standa inni í búð í þessu líka veðri. Ætli hann hafi séð hvað var að koma, maðurinn í turninum? Hann náði ekki að segja annað en þetta. Bíddu aðeins.",
            vec![("Viltu að allur bærinn heyri þetta?", Go(8)), ("Ég þarf að hugsa málið.", Bye)],
        ),
        8 => (
            "Ég vil ekki ákveða þetta einn. Það býr fólk hér við Tjörnina sem missti sína nánustu þarna suður frá. Sumt af því gæti þekkt röddina. Kannski hefur einhver beðið í þrjátíu ár eftir að heyra í honum aftur. Svo á ég náttúrlega þetta bölvaða danslag.",
            vec![("Leyfðu fólki að heyra í honum. Spilaðu plötuna.", Play), ("Geymdu hana. Spilaðu danslagið í staðinn.", Shelve), ("Bíddu með þetta.", Bye)],
        ),
        9 => (
            "Ég hélt ég yrði fljótt leiður á honum. En heyrðu hvernig hann segir þetta um daginn. Hann er svo innilega ánægður með veðrið. Ég var búinn að gleyma að maður gæti verið svona ánægður með veðrið.",
            vec![BACK, ("Ég heyri hvað þú átt við.", Bye)],
        ),
        10 => (
            "Þú stígur hálft skref aftur á bak og þakkar fyrir dansinn. Og mundu að sleppa ekki takinu fyrr en sá sem þú dansar við hefur náð jafnvægi. Það var nú eiginlega það eina sem ég var að reyna að kenna ykkur.",
            vec![("Takk fyrir dansinn, Marteinn.", Bye)],
        ),
        11 => (
            "Eina litla danslagaplötu. Hún er orðin svo slitin að maður þarf að raula með til að fylla í eyðurnar. Þetta var ágætis lag fyrstu tíu árin.",
            vec![("Segðu mér frá fimmtu plötunni.", Go(4)), FAREWELL],
        ),
        12 => (
            "Það er nú fjári erfitt að bjóða eldhúsborði upp. Maður verður að sjá um að snúa sér sjálfur. Má ég segja þér hvað mig langar að gera ef við finnum síðustu plötuna?",
            vec![("Já, endilega.", Go(13)), ("Ekki í þetta sinn.", Bye)],
        ),
        13 => (
            "Mig langar að sitja í þessum stól og hlusta eftir því hvort ég heyri í sjálfum mér hlæja. Ég hló svo mikið þetta kvöld að ég þurfti að fara út fyrir. Ég man ekki lengur hvernig það hljómaði.",
            vec![("Hvar var hún síðast?", Go(4)), ("Ég þarf að fara.", Bye)],
        ),
        14 => (
            "Jæja. Ég er búinn að tengja gjallarhornið. Ég ætla að sitja hérna í fyrsta skiptið sem hann talar yfir Tjörnina. Viltu vera hérna hjá mér á meðan?",
            vec![("Ég verð hérna aðeins.", Bye)],
        ),
        15 => (
            if has(Mark::Heard) {
                "Þá fer hún aftur í umslagið. Ef einhver spyr eftir henni getum við sest hérna hjá grammófóninum og hlustað eins og áðan. En nú, dömur mínar og herrar, er komið að dansinum."
            } else {
                "Brotin. Það var nú meiri ósköpin. Jæja, þá setjum við hitt lagið á. Þú verður að hjálpa mér með viðlagið. Ég er farinn að ruglast á því hvað er á plötunni og hvað ég hef samið sjálfur."
            },
            vec![("Þinn hægri eða minn?", Go(16)), ("Góða skemmtun.", Bye)],
        ),
        _ => ("Minn vinstri. Þinn hægri. Svona já. Nú er þetta alveg rétt.", vec![("Takk fyrir dansinn.", Bye)]),
    }
}

fn geiri(node: u32, marks: &Marks) -> Line {
    use Act::*;
    match node {
        0 => {
            let mut a = vec![("Af hverju skýturðu ekki á mig?", Go(1)), ("Er hægt að komast fram hjá hinum?", Go(2))];
            if marks.contains(&Mark::Teacher) {
                a.push(("Hefurðu hugsað meira um Hæðina?", Go(6)));
            } else if marks.contains(&Mark::Whale) {
                a.push(("Segðu mér aftur frá kennaranum þínum.", Go(3)));
            } else {
                a.push(("Hvað ertu alltaf að horfa upp í kirkjuna?", Go(3)));
            }
            a.push(("Ég fer.", Bye));
            ("Ekki líta við. Nei, það er enginn á eftir þér. Ég vil bara ekki að þeir sjái að ég sé að tala við þig. Ég tala víst svo mikið með höndunum. Segðu mér ef ég byrja á því.", a)
        }
        1 => (
            "Þegar ég sá þig fyrst var svo langt á milli okkar að ég hefði getað þóst ekki sjá þig. Svo beið ég of lengi. Nú veit ég hvernig þú lítur út.",
            vec![("Gerir það svona mikinn mun?", Go(4)), BACK, FAREWELL],
        ),
        2 => (
            "Ekki yfir torgið. Og ekki reyna að borga þeim. Hér áður fyrr gat maður rétt þeim dós og fengið að fara í gegn. Nú skjóta þeir um leið og þeir sjá til þín. Við heitum ennþá Tollarar. Ég veit ekki alveg af hverju.",
            vec![("Hefurðu sjálfur skotið á fólk?", Go(4)), BACK, ("Ég fer aðra leið.", Bye)],
        ),
        3 => (
            "Sigrún uppi í kirkju kenndi mér í þriðja bekk. Ég var alltaf með blautar ermar því ég nagaði þær í tímum. Ég byrjaði á bréfi til hennar um daginn. Ætlaði að spyrja hvort ég mætti koma til hennar. Ég kom því aldrei frá mér.",
            vec![("Á ég að spyrja fyrir þig?", Go(5)), ("Af hverju ferðu ekki bara?", Go(4)), ("Ég hef ekki heyrt neitt.", Bye)],
        ),
        4 => (
            "Ég veit hvað sumt af fólkinu heitir sem ég hef skotið á. Og það veit hvað ég heiti. Hvað myndir þú gera ef ég kæmi einn góðan veðurdag upp eftir og segðist nú vilja vera góður?",
            vec![BACK, ("Ég ætla að fara núna.", Bye)],
        ),
        5 => (
            "Ef þú segir bara Geiri veit hún ekkert hver það er. Segðu henni að ég hafi fengið átta fyrir ljóð um hval. Ekki lofa henni að ég komi. Mig langar bara að vita hvort hún myndi segja já.",
            vec![("Ég skal nefna hvalinn við hana.", AskTeacher), ("Ég vil ekki bera þetta á milli.", Bye)],
        ),
        6 => (
            "Ég geng stundum upp á götuhorn. Það er lengra en ég komst í fyrra. Þú þarft ekkert að spyrja hana aftur. Mér nægir að hún hafi sagt já einu sinni.",
            vec![("Þú veist þá hvert þú getur farið.", Bye)],
        ),
        7 => (
            "Hún mundi eftir hvalnum? Ég stal nú hálfu ljóðinu úr bók. Nei, ekki segja henni það. Hinn helmingurinn var alveg nógu góður til að fá átta.",
            vec![("Hún sagði að þú mættir koma. Án byssunnar.", AnswerGeiri), ("Ég kem aftur.", Bye)],
        ),
        _ => (
            "Já. Ég heyrði það. Viltu segja það aftur? Nei, annars. Ég ætla að standa hérna smástund og reyna að heyra fyrir mér hvernig hún sagði þetta.",
            vec![("Ég læt þig í friði.", Bye)],
        ),
    }
}

fn helgi(node: u32, marks: &Marks) -> Line {
    use Act::*;
    match node {
        0 if marks.contains(&Mark::NoHelgi) => (
            "Mig dreymdi í nótt að ég væri kominn niður á götu. Það var ekkert sérstakt að gerast þar. Það var það besta við drauminn.",
            vec![("Ætlarðu að reyna að fara niður?", Go(2)), ("Sofðu vel í nótt.", Bye)],
        ),
        0 if marks.contains(&Mark::Helgi) => (
            "Ég er að reyna að muna hvenær við töluðum saman síðast. Ekki segja mér það. Ég ætla að reyna að átta mig á því sjálfur.",
            vec![("Ætlarðu aldrei niður?", Go(2)), ("Ég trufla þig ekki lengur.", Bye)],
        ),
        0 => (
            "Ekki líta niður. Líttu á mig. Ég heiti Helgi. Ég er svo sem ekkert sérstakur á að líta en ég er skárri en gangstéttin.",
            vec![("Ertu hérna uppi öllum stundum?", Go(1)), ("Hvað sérðu héðan?", Go(3)), ("Takk fyrir hjálpina.", Bye)],
        ),
        1 => (
            "Ég tók að mér næturvaktina svo hin gætu sofið. Einu sinni þegar ég leit undan komust ræningjar inn. Nú get ég ekki sofnað nema ég viti að einhver sé á verði. Og ég treysti engum til að standa vörð nema sjálfum mér.",
            vec![("Hvað gerist ef þú ferð niður?", Go(2)), ("Ég skil.", Bye)],
        ),
        2 => (
            "Ég ætla að byrja á að fara hálfa leið. Svo ætla ég að koma upp aftur. Ég þarf fyrst að sannfæra sjálfan mig um að það sé hægt að koma upp aftur.",
            vec![("Hálfa leið er ágætis byrjun.", Bye)],
        ),
        _ => (
            "Ég sé þegar þau kveikja eldinn í kirkjunni. Og ég sé þegar Tollararnir á Hlemmi snúa sér allir í sömu átt. Ef ég væri í þínum sporum myndi ég bíða eftir því og fara svo í hina áttina.",
            vec![BACK, ("Ég skal hafa það í huga.", Bye)],
        ),
    }
}

fn otto(node: u32, marks: &Marks) -> Line {
    use Act::*;
    let has = |m| marks.contains(&m);
    match node {
        0 => {
            let mut a = vec![("Er óhætt að standa hérna?", Go(1)), ("Hvað merkir NR 2?", Go(2))];
            if has(Mark::Third) {
                a.push(("Hefurðu heyrt meira í þeirri þriðju?", Go(5)));
            } else if has(Mark::Beside) {
                a.push(("Það er önnur í Tjörninni. Númer þrjú.", Go(4)));
            }
            a.push(("Ég ætla ekki að trufla þig.", Bye));
            ("Gerðu mér greiða. Ekki hreyfa þig í smástund. Ég er að reyna að komast að því hvort það suði í henni eða í eyrunum á mér.", a)
        }
        1 => (
            "Já, ef ég kann ennþá eitthvað fyrir mér í rafmagni. Ég tók af henni hlerann. Engin kveikja. Engir vírar fyrir kveikju. Ekki einu sinni göt á grindinni til að festa hana í.",
            vec![("Hvað er þá inni í henni?", Go(3)), BACK, ("Þetta dugir mér.", Bye)],
        ),
        2 => (
            "Ég hef alltaf gengið út frá því að númer eitt hafi lent á flugvellinum. Þessi lenti hér. Svo fór ég að velta því fyrir mér hvers vegna í ósköpunum hefði þurft að mála svona stórar tölur utan á þær.",
            vec![("Til að við gætum lesið það?", Go(3)), BACK, FAREWELL],
        ),
        3 => (
            "Það kemur djúpur tónn frá gígnum. Svo tekur þessi við. Ef þú stendur mitt á milli heyrirðu báða tónana. Svo verður hljótt. Þögnin varir nákvæmlega jafn lengi og hvor tónn um sig.",
            vec![("Hvar stendurðu þegar þú hlustar?", Go(6)), ("Ég ætla að láta þig hlusta.", Bye)],
        ),
        4 => (
            "Úti í vatninu? Ég hef gengið ótal hringi í kringum Tjörnina. Stundum sýnir kortið að ég standi úti í henni miðri. Óðstu út að henni? Æ, taktu þá geislaskolið mitt. Það er ekki gott að segja hvað er í þessu vatni.",
            vec![("Takk. Hvað ætlarðu að gera núna?", TellOtto), ("Ég kem aftur seinna.", Bye)],
        ),
        5 => (
            "Ég heyrði loksins tóninn sem vantaði. Ég hefði nú átt að vera ánægður. En það er dálítið sem ég skil ekki. Þögnin á eftir er ennþá jafn löng.",
            vec![("Hvað heldurðu að þær séu margar?", Go(7)), ("Ég þarf víst að fara.", Bye)],
        ),
        6 => (
            "Ég geng stundum niður að Tjörn. Þar heyri ég best þegar það verður hljótt. Ef þú ferð þangað skaltu líta upp úr kortinu öðru hverju og gá hvar þú ert.",
            vec![BACK, ("Ég skal gera það.", Bye)],
        ),
        _ => ("Ég ætla ekki að geta mér til um það. Ég er hættur að vekja Rögnu þegar ég heyri í þeim. Nú vekur hún mig.", vec![("Vertu sæll, Ottó.", Bye)]),
    }
}

fn hekla(node: u32, q: Quest, m: Machine, marks: &Marks) -> Line {
    use Act::*;
    match node {
        0 => (
            "Ertu að bíða eftir að einhver spyrji hvert þú sért að fara? Kári er inni í hliðinu. Ég er ekki á vakt. Ég hef bara staðið svo lengi við hlið að ég veit ekki hvar annars staðar ég á að hafa mig.",
            vec![("Hjá hverjum stóðstu vaktina?", Go(1)), ("Mig vantar einhvern með mér.", Go(2)), ("Ég fer þá inn.", Bye)],
        ),
        1 => (
            "Tollurunum. Ég var yfirleitt höfð fremst. Fólk sá konu og hægði á sér. Það munaði stundum ekki nema tveimur skrefum á því hvort það kæmist fyrir horn eða ekki.",
            vec![("Af hverju hættirðu?", Go(3)), ("Get ég treyst þér?", Go(2)), ("Ég ætla ekkert með þig.", Bye)],
        ),
        2 => (
            "Ég hitti yfirleitt það sem ég miða á. Ég kann líka að halda kjafti. Og ef við hittum einhvern af gömlu félögum mínum þarftu ekki að spyrja mig hvort ég þekki hann. Ég skýt samt.",
            vec![("Komdu þá.", Join), ("Segðu mér fyrst af hverju þú hættir.", Go(3)), ("Ég fer frekar án þín.", Bye)],
        ),
        3 => (
            "Við sátum yfir matnum eitt kvöldið og ég var að sýna hinum hvernig maður sem við skutum á hafði hlaupið. Þeir hlógu svo mikið að ég varð að gera það aftur. Ég kom hingað daginn eftir.",
            vec![("Ég væri til í að hafa þig með mér.", Join), ("Ég þarf að fara.", Bye)],
        ),
        10 => {
            let mut a = vec![("Bíddu hérna.", Wait), ("Farðu heim í Skrot.", GoHome)];
            if marks.contains(&Mark::Whale) {
                a.push(("Þekkirðu Geira á bakvaktinni?", Go(11)));
            }
            if q == Quest::Done {
                a.push(("Hvað fannst þér um fólkið á Hæðinni?", Go(12)));
            }
            if m == Machine::Gone {
                a.push(("Heldurðu að Ísleifur hafi komist þangað?", Go(13)));
            }
            a.push(("Höldum áfram.", Bye));
            ("Ég er hérna. Þú þarft ekki að líta við í hvert skipti sem þú hættir að heyra í mér. Ég reyni að ganga svolítið til hliðar við þig. Það er óþarfi að bjóða upp á að eitt skot dugi á okkur.", a)
        }
        11 => (
            "Hann var sá eini sem kom að kveðja mig. Hann þóttist vera að elta mig alla leið að hliðinu í Skroti. Skaut tvisvar í loftið. Ég hef aldrei séð hann svona glaðan.",
            vec![("Höldum áfram.", Bye)],
        ),
        12 => (
            "Það tók mig hálfan dag að átta mig á að það mátti ganga út um sömu dyr og maður kom inn um. Ég var alltaf að svipast um eftir bakdyrunum. Ég ætla að reyna að fara þangað oftar.",
            vec![("Við förum þangað aftur.", Bye)],
        ),
        13 => (
            "Ég vona það. Ég vona bara að honum detti ekki í hug að leita mig uppi og segja mér hvað ég eigi eftir að gera af mér.",
            vec![("Ég líka.", Bye)],
        ),
        _ => (
            "Ég er búin að finna þrjár leiðir héðan ef við þurfum að hlaupa. Þú velur svo þá fjórðu eins og venjulega.",
            vec![("Komdu með mér.", Join), ("Farðu heim í Skrot.", GoHome), ("Bíddu hérna aðeins lengur.", Bye)],
        ),
    }
}

/// These are spread between neighbours rather than giving three people
/// living together the same greeting. None depend on the settler's sex.
const SETTLERS: &[(&str, &str, &str)] = &[
    (
        "Ertu með klukku sem gengur? Við erum eitthvað ósammála um hvort sé komið að kvöldmat eða hvort þetta sem við borðuðum áðan hafi verið kvöldmaturinn.",
        "Er svona erfitt að fylgjast með tímanum?",
        "Við borðum þegar það er bjart og sofum þegar það er dimmt. Það gengur prýðilega í september. Svo kemur júní og maður er síétandi.",
    ),
    (
        "Viltu færa þig pínulítið til vinstri? Já, takk. Ég sé ekki út fyrir þér.",
        "Eftir hverju ertu að bíða?",
        "Við sömdum um að ef hópurinn tvístraðist skyldum við hittast aftur þar sem við sáumst síðast. Það er hér. Við gleymdum að semja um hvað ætti að bíða lengi.",
    ),
    (
        "Ef þú heyrir kallað á hjálp hérna úti á götu skaltu fyrst gá hvort þú sjáir einhvern. Áður en þú hleypur af stað, meina ég.",
        "Hvað heyrðirðu?",
        "Sama kallið fjórum sinnum. Sama hóstakastið á eftir, í hvert einasta skipti. Í fimmta skiptið heyrði ég loksins hvaðan það kom. Upp úr niðurfallinu.",
    ),
    (
        "Það er nóg pláss ef þú þarft að komast úr veðrinu. Ekki setjast á það sem er blautt.",
        "Hvernig gerið þið við þakið?",
        "Í logni förum við upp og hellum vatni á það. Svo er einn hérna fyrir neðan og kallar hvar lekur. Í fyrra dugði að standa á einum stað og benda beint upp. Nú þarf að hlaupa um allt.",
    ),
    (
        "Það var farið að tala um að flytja héðan. Svo fundum við loksins út úr því hvernig við ættum að koma í veg fyrir að refirnir næðu í matinn.",
        "Hvernig farið þið að því?",
        "Við borðum hann um leið og við fáum hann. Þú hefðir átt að vera á fundinum þegar þessi tillaga kom fram. Það var búið að teikna heilan kjallara.",
    ),
    (
        "Ég þekki þennan svip. Þú ert að reyna að sjá fyrir þér hvernig hér var áður.",
        "Hvernig var hér áður?",
        "Það stóðu alltaf bílar uppi á gangstéttinni. Ég þurfti að fara út á götu með barnavagninn. Þetta var það sem ég hafði mestar áhyggjur af í lífinu. Mér fannst það alveg nóg.",
    ),
    (
        "Líttu á krummana. Sá með hvíta blettinn er alltaf fyrstur á staðinn.",
        "Fylgist þið með hröfnunum?",
        "Já, þar sem þeir hópast saman er yfirleitt einhver nýdauður. Við bíðum nú samt dálitla stund áður en við förum að gá. Stundum stendur líkið upp aftur.",
    ),
    (
        "Ætlarðu langt? Ef þú átt leið niður að Tjörn skaltu muna vel hvar þú beygir. Það er ekki víst að kortið hjálpi þér heim.",
        "Er eitthvað að kortinu?",
        "Ég gekk meðfram Tjörninni um daginn. Ef marka mátti kortið átti ég að vera úti í henni upp að höku. Það hafði ekki einu sinni blotnað undir skónum á mér.",
    ),
    (
        "Við vorum að ræða það hérna hvað sé eiginlega átt við með þessu sem stendur á dósunum. Best fyrir. Hvað gerist svo?",
        "Hvað komust þið að?",
        "Við ætluðum að prófa tvær dósir, aðra tíu árum eldri en hina. Svo borðuðum við óvart báðar án þess að gá hvor var hvor. Við þurfum að endurtaka tilraunina.",
    ),
    (
        "Það er dálítið langt síðan við fengum gest. Viltu gera svo vel að tala svolítið hátt?",
        "Heyrirðu illa?",
        "Nei, það er bara fleira fólk hérna sem langar að heyra hvað þú segir en vill ekki láta á því bera. Segðu nú eitthvað um veðrið.",
    ),
    (
        "Ég heyrði í strætó í nótt. Ég veit alveg hvernig þetta hljómar.",
        "Hvernig vissirðu að það var strætó?",
        "Fyrst ískraði í bremsunum. Svo kom þetta púst sem heyrist þegar dyrnar opnast. Ég lá og beið eftir að þær lokuðust aftur. Ég beið ansi lengi.",
    ),
    (
        "Þú ferð víða, er það ekki? Þú mátt alveg láta okkur vita ef þú finnur betri stað til að búa á.",
        "Mynduð þið flytja?",
        "Nei, við myndum líklega sitja hérna og telja okkur trú um að það væri verra þar. Það væri samt gott að vita af honum.",
    ),
    (
        "Ég er að reyna að rifja upp nöfnin á öllum götunum milli okkar og sjávar.",
        "Til hvers?",
        "Þegar ég var krakki mátti ég fara eins langt að heiman og ég kunni að vísa til vegar heim aftur. Mig langar að kenna krökkunum þetta áður en öll skiltin hverfa.",
    ),
    (
        "Taktu eftir því hvert vindurinn blæs áður en þú ferð austur fyrir gíginn.",
        "Hvar er öruggast að fara?",
        "Fylgdu vörðunum með appelsínugulu tuskunum. Einhver komst að minnsta kosti alla leið að hverri vörðu til að binda tuskuna á hana. Meiru þori ég ekki að lofa.",
    ),
    (
        "Mér finnst alltaf svo gaman þegar ókunnugt fólk segir góðan daginn fyrst.",
        "Góðan daginn.",
        "Góðan daginn sömuleiðis. Já. Svona gerðum við þetta. Mér var farið að detta í hug að mig hefði bara dreymt það.",
    ),
    (
        "Ég hef verið með sama lagið á heilanum síðan í fyrravetur. Eða réttara sagt fyrstu þrjá tónana. Ég kann ekki meira.",
        "Hefurðu talað við Martein við Hljómskálann?",
        "Já, ég raulaði þá fyrir hann. Hann kunni tuttugu og sex lög sem byrjuðu svona og spilaði þau öll á tennurnar. Ekkert þeirra var rétta lagið.",
    ),
    (
        "Við eigum eina sæng saman. Það gengur ágætlega svo lengi sem okkur syfjar ekki á sama tíma.",
        "Hvað gerið þið þá?",
        "Þá fær sá sængina sem fór síðast út. Ég hef aldrei séð fólk svona keppast um að fara út með ruslið.",
    ),
];

fn script(who: Who, node: u32, q: Quest, m: Machine, marks: &Marks, bag: &Bag) -> Line {
    use Act::*;
    let has = |m| marks.contains(&m);
    if who == HELGI.0 {
        return helgi(node, marks);
    }
    match (who, node) {
        (Who::Sigrun, _) => sigrun(node, q, marks, bag),
        (Who::Lulli, _) => lulli(node, marks, bag),
        (Who::Geiri, _) => {
            let (s, mut a) = geiri(node, marks);
            if node == 0 && has(Mark::Whale) && !has(Mark::Teacher) && has(Mark::Asked) {
                a.insert(0, ("Ég talaði við Sigrúnu. Hún man eftir þér.", Go(7)));
            }
            (s, a)
        }
        (Who::Isleifur, _) => isleifur(node, m, marks, bag),
        (Who::Marteinn, _) => marteinn(node, marks, bag),
        (Who::Otto, _) => otto(node, marks),
        (Who::Hekla, _) => hekla(node, q, m, marks),
        (Who::Bjarki, 0) => (
            if q == Quest::Done && has(Mark::Laundry) {
                "Ég á hreinar umbúðir. Ég er meira að segja farinn að henda þeim ef þær detta á gólfið. Jæja, hvað amar að þér?"
            } else if q == Quest::Done {
                "Ég var á fjórum fótum hérna áðan að leita að tönn. Enginn vildi trúa mér. Héldu allir að ég væri að orna mér á gólfinu. Jæja, hvað get ég gert fyrir þig?"
            } else {
                "Bjarki heiti ég. Ég var tannlæknir. Ef það er eitthvað annað en tannpína sem hrjáir þig skaltu segja mér það strax. Ég gleymi mér stundum og bið fólk að gapa."
            },
            vec![("Geturðu gert að sárunum?", Heal), ("Notaðu einn skammt af geislaskolinu mínu.", Decontaminate), ("Ég þarf hjálp við að hætta að taka lyf.", Go(1)), ("Hvað áttu til sölu?", Trade), ("Má ég spyrja þig um svolítið?", Go(2)), ("Það er ekkert að mér.", Bye)],
        ),
        (Who::Bjarki, 1) => (
            "Já. Þú þarft ekki að segja mér hvernig þetta byrjaði. Ég vil að þú getir komið hingað aftur án þess að kvíða því að hitta mig af því að þú sagðir mér of mikið síðast. Eigum við að koma þessu frá?",
            vec![("Já. Hjálpaðu mér að losna við þetta.", Wean), ("Ég treysti mér ekki til þess núna.", Bye)],
        ),
        (Who::Bjarki, 2) => (
            "Ef þú ætlar að spyrja hvort ég hafi leyfi til að stunda lækningar er svarið nei. Var það eitthvað annað?",
            vec![("Hvað gerir geislunin mér?", Go(3)), ("Hvað eru draugarnir?", Go(4)), ("Ég hef ekki talað við neinn í sjö ár.", Go(5)), ("Ert það þú sem spilar á orgelið?", Go(6)), BACK, FAREWELL],
        ),
        (Who::Bjarki, 3) => (
            "Þú getur borðað nægju þína af dósamat og samt farið þverrandi með hverjum deginum. Geislunina sefurðu ekki úr þér. Komdu til mín með einn skammt af geislaskoli og ég skal hreinsa þetta úr þér í eitt skipti fyrir öll. Þangað til næst, auðvitað.",
            vec![BACK, ("Ég skal passa mig.", Bye)],
        ),
        (Who::Bjarki, 4) => (
            "Ég þekkti einn á fyllingunum í jöxlunum. Mér fannst það verra en ef ég hefði þekkt hann í sjón. Þeir geta legið árum saman án þess að hreyfa sig. Ef þú sérð einn inni í húsi skaltu fara aftur út.",
            vec![BACK, ("Ég skal muna það.", Bye)],
        ),
        (Who::Bjarki, 5) => (
            "Þá skaltu ekki láta þér bregða þótt það taki á að sitja til borðs með öðru fólki. Það er voðaleg vinna að fylgjast með sex samtölum í einu. Komdu bara hingað til mín ef þig langar að fá að þegja.",
            vec![("Þetta er nú þegar dálítið erfitt.", Go(7)), ("Takk, Bjarki.", Bye)],
        ),
        (Who::Bjarki, 6) => (
            "Já. Bara með annarri hendinni enn sem komið er. Sigrún segist stundum heyra að það sé spilað með báðum. Ég hef beðið hana að vera ekki að segja mér frá því.",
            vec![BACK, ("Haltu áfram að æfa þig.", Bye)],
        ),
        (Who::Bjarki, _) => ("Jæja. Þá sitjum við bara hérna. Ég ætla að skoða á mér neglurnar á meðan, svo þér finnist þú ekki þurfa að horfa á mig.", vec![("Sitja smástund.", Bye)]),

        (Who::Una, 0) => (
            "Ef þú hallar höfðinu svolítið og lokar öðru auganu sérðu hvar þetta skip endar og hitt tekur við.",
            vec![("Hvaða hitt?", Go(1)), ("Ertu að bíða eftir skipi?", Go(2)), ("Ég sé bara Sólfarið.", Go(3)), ("Ég skal ekki skyggja á þig.", Bye)],
        ),
        (Who::Una, 1) => (
            "Það eru ljós niðri í sjónum. Þau koma fyrir nesið um fjögurleytið og fylgja ströndinni. Þegar þau fara fram hjá Sólfarinu er eitt ljós undir hverri ár.",
            vec![("Hefur einhver annar séð þau?", Go(4)), ("Ég ætla að horfa út á sjóinn.", Bye)],
        ),
        (Who::Una, 2) => (
            "Ég beið niðri við höfn eftir varðskipinu sem átti að sækja okkur. Ég var með allar mínar eigur í einum poka. Svo fór ég að taka upp úr honum aftur. Fyrst tannburstann. Svo hitt smám saman. Nú á ég heima hérna.",
            vec![("Kom það nokkurn tíma?", Go(4)), ("Ertu aldrei hrædd?", Go(5)), FAREWELL],
        ),
        (Who::Una, 3) => (
            "Það var einmitt það sem ég vildi heyra. Stundum get ég ekki greint þau að dögum saman. Þá er gott að fá einhvern til að segja mér hvað hann sér.",
            vec![("Hvað sérðu sjálf?", Go(1)), ("Ég sé líka þig.", Go(6)), FAREWELL],
        ),
        (Who::Una, 4) => (
            "Nei, það kom ekkert varðskip. En Stella á Granda sér líka ljósin í sjónum. Spurðu hana. Hún er farin að heilsa þeim. Það þori ég ekki.",
            vec![BACK, ("Ég skal spyrja hana.", Bye)],
        ),
        (Who::Una, 5) => (
            "Jú. Einkum þegar sjórinn er spegilsléttur og ég sé langt niður í hann. Þá reyni ég að horfa á eitthvað sem ég veit að er hérna. Á þig, til dæmis.",
            vec![("Ég get verið hérna svolitla stund.", Bye)],
        ),
        (Who::Una, _) => ("Já. Það er gott. Segðu það endilega aftur næst þegar þú gengur hér fram hjá.", vec![("Ég skal gera það.", Bye)]),

        (Who::Stella, 0) => (
            "Ef þú ert að leita að vinnu til sjós er ég með mesta úrvalið af ónýtum bátum á landinu. Ef þú ert að leita að einhverju í matinn er útlitið heldur skárra.",
            vec![("Hvað ertu með til sölu?", Trade), ("Hvernig komst togarinn hingað?", Go(1)), ("Hefurðu séð ljósin úti fyrir nesinu?", Go(2)), ("Hvernig er að róa héðan?", Go(3)), ("Hvað þarf ég að varast á landi?", Go(4)), ("Góðan daginn, skipstjóri.", Bye)],
        ),
        (Who::Stella, 1) => (
            "Fyrst hvarf sjórinn undan okkur. Við sátum á leirnum og skrúfan malaði grjót. Svo kom sjórinn aftur. Ég var enn að reyna að koma vélinni í gang þegar við fórum yfir hafnargarðinn. Það hefði nú verið saga til næsta bæjar ef við hefðum komist yfir fyrir eigin vélarafli.",
            vec![("Og svo varðstu hér um kyrrt?", Go(5)), BACK, FAREWELL],
        ),
        (Who::Stella, 2) => (
            "Ég læt eitt ljós loga á móti. Ég byrjaði á því áður en ég vissi að þau væru í kafi. Nú þori ég ekki annað en að halda því áfram. Þau gætu haldið að eitthvað hefði komið fyrir okkur.",
            vec![("Hafa þau nokkurn tíma svarað?", Go(6)), BACK, FAREWELL],
        ),
        (Who::Stella, 3) => (
            "Þorskurinn er kominn aftur. Hann er ágætur ef maður sker vel frá hryggnum. Passaðu þig á flökunarvélmennunum. Þau eru enn að reyna að vinna upp það sem þau misstu úr fyrstu vikuna og eru hætt að gera upp á milli fisktegunda.",
            vec![BACK, ("Ég fer varlega.", Bye)],
        ),
        (Who::Stella, 4) => (
            "Tollarana á torgunum. Þeir gefa þér ekki færi á að segja hvað þú heitir. Og fólkið við gíginn sem kallar sig Glóðina. Ég missti tvö úr áhöfninni minni þangað. Þau ætluðu rétt að skreppa að hlýja sér.",
            vec![("Komu þau ekki aftur?", Go(7)), BACK, FAREWELL],
        ),
        (Who::Stella, 5) => (
            "Ég fór einu sinni niður á bryggju og þurfti að horfa upp á við til að sjá skipið mitt. Það er ekkert sérlega gott fyrir skipstjóra að sjá svoleiðis. Ég kann betur við mig um borð.",
            vec![BACK, ("Gangi þér vel, Stella.", Bye)],
        ),
        (Who::Stella, 6) => (
            "Einu sinni slökkti ég til að skipta um peru. Þá stönsuðu þau. Ég held ég hafi aldrei verið eins lengi að skrúfa í eina ljósaperu. Mér skalf svo á höndunum.",
            vec![BACK, ("Láttu ljósið loga.", Bye)],
        ),
        (Who::Stella, _) => (
            "Annað þeirra kom. Orðið svo stórt að það gat ekki beygt sig nógu mikið til að komast inn um dyrnar. Ég varð að fara út með matinn. Ef þú sérð svona haugbúa skaltu koma þér inn í hús.",
            vec![BACK, ("Mér þykir leitt að heyra þetta.", Bye)],
        ),

        (Who::Gunnar, 0) => (
            "Sko, nuddaðu þessu milli fingranna. Finnurðu moldarlyktina? Í tuttugu ár var sama lykt af þessu og þegar kviknar í rafmagnstöflu. Nú er þetta farið að lykta eins og mold.",
            vec![("Hvernig fórstu að því að rækta hérna?", Go(1)), ("Hvað ertu að rækta?", Go(2)), ("Hvernig gengur ykkur Sigrúnu að vinna saman?", Go(3)), ("Hvað eru þetta fyrir vörður?", Go(4)), ("Ég skal ekki tefja þig.", Bye)],
        ),
        (Who::Gunnar, 1) => (
            "Við mokuðum efsta laginu burt og þá var ekkert eftir nema grjót. Það tók eitt sumar að komast að því að það væri hægt að rækta rófur í grjóti. Svo tók sjö sumur að fá fólk til að hætta að kvarta yfir rófunum.",
            vec![BACK, ("Þetta er myndarlegt hjá ykkur.", Bye)],
        ),
        (Who::Gunnar, 2) => (
            "Rófur, kartöflur og grænkál. Sjálfan langar mig að rækta blóm. Það gengur illa að fá það samþykkt á fundum. Þau vilja vita hvað komi margar máltíðir út úr hverjum fermetra.",
            vec![("Prófaðu að setja niður eitt.", Go(5)), BACK, FAREWELL],
        ),
        (Who::Gunnar, 3) => (
            if q == Quest::Done {
                "Við vorum saman að tengja dæluna. Hún hélt á ljósinu og var svo spennt að hún lýsti beint í augun á mér í hvert skipti sem ég bað hana að lýsa betur. Mér þykir afskaplega vænt um hana. Ég er feginn að það þurfti bara að tengja þetta einu sinni."
            } else {
                "Á hverjum einasta fundi leggur hún til að við borðum fleiri rófur en við ræktum. Ég hef bent henni á þetta. Hún segir að ég eigi þá bara að rækta fleiri. Annars kemur okkur prýðilega saman."
            },
            vec![BACK, ("Ég skil ykkur bæði.", Bye)],
        ),
        (Who::Gunnar, 4) => (
            "Við hlóðum þær meðfram þeim leiðum þar sem mælirinn hafði hægt um sig alla leið. Appelsínugulu tuskurnar eru til þess að fólk sjái vörðurnar í snjó. Ef það vantar tuskuna skaltu ekki treysta því að leiðin sé greið.",
            vec![BACK, ("Gott að vita.", Bye)],
        ),
        (Who::Gunnar, _) => (
            "Ég er reyndar búinn að því. Ég kalla þetta tilraunareit á fundunum. Það er mikill áhugi á tilraunum.",
            vec![("Ég segi engum.", Bye)],
        ),

        (Who::Kari, 0) => (
            "Þú mátt fara inn. Ef einhver spyr þá er ég búinn að fara með þér yfir reglurnar um meðferð elds og sprengiefna. Það er óþarfi að standa hérna í allan dag.",
            vec![("Hverjar eru reglurnar?", Go(1)), ("Hvað er þetta þarna inni?", Go(2)), ("Hver heldur vörð með þér?", Go(3)), ("Takk fyrir.", Bye)],
        ),
        (Who::Kari, 1) => (
            "Ekki kveikja í bænum. Ekki sprengja bæinn í loft upp. Það sem tekur tíma er að fara yfir hvað telst til bæjarins. Ragna vill hafa hálft Klambratúnið með.",
            vec![BACK, ("Ég skal reyna að standa mig.", Bye)],
        ),
        (Who::Kari, 2) => (
            "Þetta er sprengjan sem sprakk ekki. Þegar ég var lítill mátti ég ekki leika mér á henni nema einhver fullorðinn væri með. Talaðu við Ottó ef þig langar að vita meira. Sjálfur er ég að reyna að vita sem minnst.",
            vec![BACK, ("Ég skal finna hann.", Bye)],
        ),
        (Who::Kari, _) => (
            "Hekla stendur stundum hérna fyrir utan. Hún var í Tollurunum. Segist ekki vera á vakt en kallar samt á mig þegar hún sér einhvern af gömlu félögunum nálgast. Það munar heilmiklu að fá þessa örlitlu viðvörun.",
            vec![BACK, FAREWELL],
        ),

        (Who::Ragna, 0) => (
            "Þetta er Skrot. Ég heiti Ragna og er bæjarstjóri þangað til einhver annar nennir því. Ég auglýsi starfið laust á hverju vori. Nú eru komin fjórtán ár. Hvað vantar þig?",
            vec![("Mig langar að sjá hvað þú átt til sölu.", Trade), ("Hver á bæinn?", Go(1)), ("Er ekki hættulegt að búa svona nálægt sprengju?", Go(2)), ("Hvað þarf til að fá að búa hér?", Go(3)), ("Ég er bara að skoða mig um.", Bye)],
        ),
        (Who::Ragna, 1) => (
            "Það fer eftir því um hvaða vegg þú ert að tala. Sex heimili eiga vesturvegginn. Hliðið var einu sinni hluti af flugvél. Ég á helminginn af því. Því miður eru báðar lamirnar á hinum helmingnum. Þetta var afleit skipting.",
            vec![BACK, ("Ég ætla að skoða hliðið betur.", Bye)],
        ),
        (Who::Ragna, 2) => (
            if has(Mark::Third) {
                "Ottó sagði mér frá þessari í Tjörninni. Mér varð svo mikið um það að ég boðaði til fundar og lagði til að við flyttum bæinn. Þá vantaði bara einhvern sem gæti bent okkur á stað þar sem örugglega væri engin sprengja."
            } else {
                "Við sváfum hér í sex nætur áður en við sáum hana. Á sjöunda degi gengum við um allan bæ að leita að betri stað. Við vorum komin aftur fyrir kvöldmat."
            },
            vec![("Hvað segir Ottó?", Go(4)), BACK, FAREWELL],
        ),
        (Who::Ragna, 3) => (
            "Þú kemur með eitthvað sem heldur úti vatni eða vindi. Svo færðu að sitja bæjarfund. Ef þér líst ennþá vel á okkur að fundi loknum er það yfirleitt gagnkvæmt.",
            vec![BACK, ("Ég læt vita ef ég finn eitthvað.", Bye)],
        ),
        (Who::Ragna, _) => (
            "Ottó segir að hún springi ekki. Ég hef beðið hann um að láta þar við sitja þegar hann talar við fólk sem er að hugsa um að setjast að hjá okkur.",
            vec![BACK, FAREWELL],
        ),

        (Who::Disa, 0) => (
            "Þú mátt alveg sitja hérna þótt þú kaupir ekkert. Ég er búin að reka kaffihús án kaffis svo lengi að ég ætla nú ekki að fara að gera kröfur til gestanna.",
            vec![("Má ég sjá hvað þú átt?", Trade), ("Geturðu gert að sárunum mínum?", Heal), ("Hvað er að frétta úr bænum?", Go(1)), ("Hvenær fékkstu síðast kaffi?", Go(3)), ("Takk, ég staldra aðeins við.", Bye)],
        ),
        (Who::Disa, 1) => (
            if has(Mark::Welcome) {
                "Þú komst inn í Hörpu á miðann! Ég sagði þeim það. Sögðu þau góða kvöldið við þig? Kári sá mann fara þarna inn fyrir hádegi og þau sögðu góða kvöldið við hann líka."
            } else {
                "Kári sá mann ganga óáreittan fram hjá öllum vélmennunum í Hörpu. Þau voru meira að segja voðalega kurteis við hann. Ég er búin að segja Sigrúnu þetta þrisvar. Hún trúir mér ekki."
            },
            vec![("Hvernig fór hann að því?", Go(2)), BACK, FAREWELL],
        ),
        (Who::Disa, 2) => (
            "Hann var með boðsmiða úr Þjóðleikhúsinu og ekkert í höndunum. Miðann þarftu bara að hafa á þér. En ef þú tekur upp eitthvað sem gæti talist vopn er úti um friðinn. Hann komst að því á leiðinni út þegar hann tók upp regnhlífina.",
            vec![BACK, ("Takk fyrir ábendinguna.", Bye)],
        ),
        (Who::Disa, _) => (
            "Fyrir níu árum. Ég fann eina baun í saumnum á gömlum kaffipoka. Ég hellti þrisvar upp á hana. Í þriðja skiptið fann enginn kaffibragð nema ég og ég held að ég hafi verið að þykjast.",
            vec![BACK, ("Ég skal hugsa til þín ef ég finn kaffi.", Bye)],
        ),

        (Who::Halldor, 0) => (
            "Þarftu endilega að fara á fætur strax? Leggstu bara aftur ef þú getur. Ég var rétt kominn fram á gólf.",
            vec![("Hvernig komstu hingað?", Go(1)), ("Er þetta rúmið þitt?", Go(2)), ("Ég ætla að fara.", Bye)],
        ),
        (Who::Halldor, 1) => (
            "Ég veit bara að mér hlýnar á iljunum þegar einhver sefur hérna. Þá get ég staðið upp. Fyrst stend ég alveg kyrr og prófa að hreyfa tærnar. Svo geng ég kannski svolítið um.",
            vec![("Hvar ertu annars?", Go(3)), ("Ég skal leyfa þér að ganga um.", Bye)],
        ),
        (Who::Halldor, 2) => (
            "Já, einu sinni. Ég bjó í Bjarnaborg áður en þeir settu mig inn. Síðasta kvöldið hélt ég mér vakandi svo ég myndi örugglega muna hvernig það væri að liggja í þessu rúmi.",
            vec![("Hvert fóru þeir með þig?", Go(3)), ("Ég skal færa mig.", Bye)],
        ),
        (Who::Halldor, 3) => (
            "Í fjórða klefa í Hegningarhúsinu. Halldór heiti ég. Þeir opnuðu fyrir okkur þegar rúðurnar fóru en ég vildi ekki fara. Ég held ég liggi þar ennþá. Ég hef ekki séð mig lengi.",
            vec![("Á ég að fara og gá að þér?", Go(4)), ("Það er gott að hitta þig, Halldór.", Bye)],
        ),
        (Who::Halldor, _) => (
            "Nei. Ég myndi rísa upp og ráðast á þig. Ef þú ferð þangað samt þá eru þrír skammtar af geislaskoli hinum megin í húsinu. Þú mátt eiga þá. Reyndu bara að vekja mig ekki á báðum stöðum í einu.",
            vec![("Ég skal fara hljóðlega.", Bye)],
        ),

        (Who::Thordis, 0) => (
            "Þórdís heiti ég. Ég sé um afgreiðsluna og alla rafsuðu. Sé það út af reikningi sem þú ert hérna þá tek ég líka við kvörtunum. Þær eru afgreiddar í þeirri röð sem þær berast.",
            vec![("Hvað áttu til sölu?", Trade), ("Hvernig smíðuðuð þið brynjurnar?", Go(1)), ("Hvað skulda verðirnir ykkur?", Go(2)), ("Hvað kostar að láta gera við?", Go(3)), ("Ég er bara að líta við.", Bye)],
        ),
        (Who::Thordis, 1) => (
            "Þetta var vélstjóraskóli. Hér var allt til. Teikningar, rennibekkir, lyftur. Það sem tók lengstan tíma var að fá einhvern til að fara í fyrstu brynjuna svo við gætum prófað hana.",
            vec![("Hvað varð um þann sem prófaði hana?", Go(4)), BACK, FAREWELL],
        ),
        (Who::Thordis, 2) => (
            "Það er auðvitað trúnaðarmál hvað hver og einn skuldar. Ég get sagt þér að það er dýrt að halda tveimur svona brynjum í gangi. Við gefum viðskiptavinum okkar kost á að taka þátt í þeim kostnaði.",
            vec![("Fá verðirnir þá ekkert kaup?", Go(5)), BACK, FAREWELL],
        ),
        (Who::Thordis, 3) => (
            "Það fer eftir því hvað er að. Ég geri þér tilboð og þú skrifar undir áður en ég geri handtak. Ef viðgerðin er lífsnauðsynleg og þú átt ekki fyrir henni finnum við alltaf einhverja leið.",
            vec![("Eins og hjá fólkinu í brynjunum?", Go(2)), BACK, ("Ég ætla aðeins að hugsa málið.", Bye)],
        ),
        (Who::Thordis, 4) => (
            "Hann gekk út. Ég hef ekki fengið brynjuna aftur og get því miður ekkert fullyrt um hvernig hún hefur reynst honum.",
            vec![BACK, FAREWELL],
        ),
        (Who::Thordis, _) => (
            "Jú, auðvitað. Við drögum kaupið frá skuldinni fyrir hverja unna klukkustund. Brynjuleigan reiknast hins vegar allan sólarhringinn. Þú mátt ekki rugla þessu tvennu saman.",
            vec![BACK, ("Ég held ég skilji þetta ágætlega.", Bye)],
        ),
        (Who::Suit(0), 0) => (
            "Ef þú biður hana um tilboð skaltu láta hana skrifa niður hvað það kostar að hafna því.",
            vec![("Hvað þurftir þú að láta laga?", Go(1)), ("Hvað skuldarðu mikið núna?", Go(2)), ("Takk fyrir ráðið.", Bye)],
        ),
        (Who::Suit(0), 1) => (
            "Ofn. Þetta var í janúar og við vorum að frjósa í hel. Hann hefur reynst afskaplega vel eftir því sem ég best veit. Ég hef ekki verið heima í janúar síðan.",
            vec![("Hvað áttu mikið eftir?", Go(2)), ("Ég vona að þú komist heim.", Bye)],
        ),
        (Who::Suit(0), _) => (
            "Í fyrradag var skuldin ellefu dósum lægri en þegar ég byrjaði. Í gær var skipt um legu í öðru hnénu. Ég hef ekki þorað að spyrja í dag.",
            vec![("Ég skil.", Bye)],
        ),
        (Who::Suit(_), 0) => (
            "Viltu koma alveg beint fyrir framan mig? Ég sé bara það sem er á milli þessara tveggja strika.",
            vec![("Geturðu ekki snúið höfðinu?", Go(1)), ("Hefurðu reynt að fara héðan?", Go(2)), ("Ég skal færa mig.", Bye)],
        ),
        (Who::Suit(_), 1) => (
            "Jú, inni í hjálminum. Það er bara ekkert að sjá út um hliðarnar. Ég get reyndar snúið höfðinu ótrúlega langt. Ég komst að því í fyrrinótt þegar ég var að reyna að klóra mér í eyranu.",
            vec![BACK, FAREWELL],
        ),
        (Who::Suit(_), _) => (
            "Ég gæti gengið af stað núna. En eftir nokkra klukkutíma þyrfti að hlaða brynjuna og þá kæmist ég hvorki aftur á bak né áfram. Hér veit ég að minnsta kosti að einhver kemur með snúruna.",
            vec![("Ég vona að einhver komi fljótlega.", Bye)],
        ),

        (Who::Bot(_), 10) => (
            "Ég fylgi þér. Ef ég missi sjónar á þér reikna ég út hvar þú ættir að vera. Þú ert sjaldnast þar.",
            vec![("Bíddu hér.", Wait), ("Farðu heim í kjallarann.", GoHome), ("Höldum áfram.", Bye)],
        ),
        (Who::Bot(_), _) => (
            "Bið lokið. Þú ert hér. Á ég að byrja að bíða aftur?",
            vec![("Nei, komdu með mér.", Join), ("Farðu heim í kjallarann.", GoHome), ("Já. Bíddu áfram.", Bye)],
        ),

        (Who::Settler(n), _) => {
            let (greeting, question, answer) = SETTLERS[(n as usize * 7 + n as usize / 17) % SETTLERS.len()];
            if node == 0 {
                (greeting, vec![(question, Go(1)), FAREWELL])
            } else {
                (answer, vec![("Takk fyrir spjallið.", Bye)])
            }
        }
    }
}

fn complete(title: &str, pl: &mut Player, log: &mut Log) {
    log.say(format!("VERKEFNI LOKIÐ: {title}. +{} reynsla", pl.worth(QUEST)));
    pl.learn(QUEST, log);
}

fn give(pl: &mut Player, log: &mut Log, i: Item, n: u32) {
    if n != 0 {
        pl.bag.add(i, n);
        log.say(format!("Bætt við: {} ({n})", i.def().name));
    }
}

/// Dialogue acts are checked again here. A reward never depends on how many
/// times the player opened the conversation or revisited a particular node.
pub fn choose(act: Act, who: Who, q: &mut Quest, m: &mut Machine, rig: &mut Rig, pl: &mut Player, log: &mut Log) -> Mode {
    use Act::*;
    let talk = |n| Mode::Talk(who, n);
    match act {
        Go(n) => {
            if who == Who::Sigrun && n == 15 && pl.marks.contains(&Mark::Whale) {
                pl.marks.insert(Mark::Asked);
            }
            return talk(n);
        }
        Bye => {}
        Arrive => {
            if who == Who::Sigrun && *q == Quest::FindHill {
                *q = Quest::AtHill;
                log.say("VERKEFNI LOKIÐ: Ljósið á hæðinni");
                return talk(19);
            }
        }
        Accept => {
            if who == Who::Sigrun && matches!(*q, Quest::AtHill | Quest::FindHill) {
                *q = Quest::GetController;
                log.say("NÝTT VERKEFNI: Heitt vatn");
                if pl.bag.count(Item::PumpController) > 0 {
                    return talk(0);
                }
            }
        }
        HandOver | Laundry => {
            if who != Who::Sigrun || *q != Quest::GetController || !pl.bag.take(Item::PumpController, 1) {
                return Mode::Play;
            }
            if act == Laundry {
                pl.marks.insert(Mark::Laundry);
            }
            *q = Quest::Done;
            for (i, n) in [(Item::Rifle, 1), (Item::RifleAmmo, 20), (Item::ArmourPlate, 1), (Item::MedKit, 2)] {
                give(pl, log, i, n);
            }
            complete("Heitt vatn", pl, log);
            return talk(10);
        }
        Seek => {
            if who == Who::Isleifur && *m == Machine::Unmet {
                *m = Machine::Seeking;
                log.say("NÝTT VERKEFNI: Morguninn áður");
                if all_parts(&pl.bag) {
                    return talk(0);
                }
            }
        }
        Launch | Write => {
            if who != Who::Isleifur || *m != Machine::Seeking || !all_parts(&pl.bag) {
                return Mode::Play;
            }
            for (i, _) in PARTS {
                pl.bag.take(i, 1);
            }
            if act == Write {
                pl.marks.insert(Mark::UnderTable);
            }
            *m = Machine::Gone;
            rig.t = Some(0.0);
            complete("Morguninn áður", pl, log);
            log.say(if act == Write {
                "Ísleifur: Ég skal skrifa stórt. Það er dimmt undir borðinu."
            } else {
                "Ísleifur: Sjö að morgni. Nú má ég ekki verða of seinn."
            });
        }
        WantRecord => {
            if who == Who::Marteinn && !record_done(&pl.marks) && pl.marks.insert(Mark::Record) {
                log.say("Marteinn fellir niður 565.750 krónur í vanskilagjöld.");
                log.say("NÝTT VERKEFNI: Fimmta platan");
                if pl.bag.count(Item::Record) > 0 {
                    return talk(0);
                }
            }
        }
        Play | Shelve | Dance => {
            if who != Who::Marteinn || !pl.marks.contains(&Mark::Record) || pl.marks.contains(&Mark::Played) || pl.bag.count(Item::Record) == 0 {
                return Mode::Play;
            }
            let first = !record_done(&pl.marks);
            if act != Dance {
                pl.bag.take(Item::Record, 1);
                pl.marks.insert(Mark::Heard);
            }
            if act == Play {
                pl.marks.remove(&Mark::Dance);
                pl.marks.insert(Mark::Played);
            } else {
                pl.marks.insert(Mark::Dance);
            }
            if first {
                complete("Fimmta platan", pl, log);
            }
            return talk(if act == Play { 14 } else { 15 });
        }
        TellOtto => {
            if who == Who::Otto && pl.marks.contains(&Mark::Beside) && pl.marks.insert(Mark::Third) {
                give(pl, log, Item::RadFlush, 2);
                return talk(5);
            }
        }
        Heal => {
            pl.limbs = [0.0; 3];
            (pl.needs.wound, pl.needs.infected) = (None, false);
            pl.hp = pl.max_hp();
            log.say("Búið er um sárin.");
        }
        Trade => return Mode::Trade(who),
        Join => {
            pl.call(who, true);
            if !who.is_bot() {
                log.say("Hekla: Ég fer á eftir þér. Láttu mig vita ef þú ætlar að snúa við.");
            }
        }
        Wait => pl.call(who, false),
        GoHome => pl.send_home(who),
        Wean => {
            log.say(if pl.hooked.is_empty() {
                "Bjarki: Það er ekkert sem þú þarft að venja þig af."
            } else {
                "Bjarki: Jæja. Nú ætti löngunin að vera farin."
            });
            pl.hooked.clear();
        }
        Courier => {
            if who == Who::Lulli && !round_started(&pl.marks) && !pl.marks.contains(&Mark::LulliDead)
                && !pl.marks.contains(&Mark::Paid) && !pl.marks.contains(&Mark::Closed)
            {
                pl.marks.insert(Mark::Courier);
                give(pl, log, Item::Cocaine, 3);
                log.say("NÝTT VERKEFNI: Heimsending");
            }
        }
        Deliver | Refuse => {
            if let Some(r) = stop(who) && delivering(&pl.marks) && !r.settled(&pl.marks) {
                if act == Deliver {
                    if !pl.bag.take(Item::Cocaine, 1) {
                        return talk(OFFER);
                    }
                    pl.marks.insert(r.yes);
                } else {
                    pl.marks.insert(r.no);
                }
                if waiting(&pl.marks) == 0 {
                    log.say(if pl.marks.contains(&Mark::LulliDead) { CLOSE } else { PAY });
                }
                return talk(if act == Deliver { THANKS } else { REFUSED });
            }
        }
        Collect => {
            if who != Who::Lulli || !delivering(&pl.marks) || waiting(&pl.marks) != 0 || pl.marks.contains(&Mark::LulliDead) {
                return Mode::Play;
            }
            let n = delivered(&pl.marks);
            let back = (3 - n).min(pl.bag.count(Item::Cocaine));
            if back > 0 {
                pl.bag.take(Item::Cocaine, back);
                log.say(format!("Skilað til Lúlla: Kókaín ({back})"));
            }
            pl.marks.insert(Mark::Paid);
            give(pl, log, Item::Krona, 50 * n);
            complete("Heimsending", pl, log);
            return talk(7);
        }
        CloseBooks => {
            if who == Who::Sigrun && delivering(&pl.marks) && waiting(&pl.marks) == 0 && pl.marks.contains(&Mark::LulliDead) {
                pl.marks.insert(Mark::Closed);
                complete("Heimsending", pl, log);
                return talk(36);
            }
        }
        AskTeacher => {
            if who == Who::Geiri {
                pl.marks.insert(Mark::Whale);
                log.say("Geiri: Átta. Ekki níu. Hún man kannski eftir því.");
            }
        }
        AnswerGeiri => {
            if who == Who::Geiri && pl.marks.contains(&Mark::Asked) {
                pl.marks.insert(Mark::Teacher);
                return talk(8);
            }
        }
        Decontaminate => {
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

    struct Run {
        pl: Player,
        q: Quest,
        m: Machine,
        rig: Rig,
        log: Log,
    }

    impl Run {
        fn new() -> Self {
            Self {
                pl: Player::new(&crate::world::make().0),
                q: Quest::default(),
                m: Machine::default(),
                rig: Rig::default(),
                log: Log::default(),
            }
        }
        fn act(&mut self, who: Who, a: Act) -> Mode {
            choose(a, who, &mut self.q, &mut self.m, &mut self.rig, &mut self.pl, &mut self.log)
        }
        fn offers(&self, who: Who, n: u32, a: Act) -> bool {
            line(who, n, self.q, self.m, &self.pl.marks, &self.pl.bag).1.iter().any(|x| x.1 == a)
        }
        fn goals(&self) -> Vec<(String, &'static str)> {
            goals(self.q, self.m, &self.pl.marks, &self.pl.bag)
        }
    }

    #[test]
    fn early_finds_and_rewards() {
        use Act::*;
        let mut r = Run::new();
        for (i, _) in PARTS {
            r.pl.bag.add(i, 1);
        }
        r.pl.bag.add(Item::Record, 1);
        r.pl.bag.add(Item::PumpController, 1);
        assert_eq!(r.act(Who::Isleifur, Seek), Mode::Talk(Who::Isleifur, 0));
        assert!(r.offers(Who::Isleifur, 7, Write));
        r.act(Who::Isleifur, Write);
        assert_eq!(r.m, Machine::Gone);
        assert_eq!(r.rig.t, Some(0.0));
        assert!(r.pl.marks.contains(&Mark::UnderTable));
        assert!(PARTS.iter().all(|(i, _)| r.pl.bag.count(*i) == 0));
        let xp = r.pl.xp;
        r.act(Who::Isleifur, Launch);
        assert_eq!(r.pl.xp, xp);

        assert_eq!(r.act(Who::Marteinn, WantRecord), Mode::Talk(Who::Marteinn, 0));
        r.act(Who::Marteinn, Dance);
        let xp = r.pl.xp;
        assert_eq!(r.pl.bag.count(Item::Record), 1);
        assert!(r.offers(Who::Marteinn, 0, Go(5)));
        r.act(Who::Marteinn, Play);
        assert_eq!(r.pl.xp, xp);
        assert_eq!(r.pl.bag.count(Item::Record), 0);
        assert!(r.pl.marks.contains(&Mark::Played));
        assert!(!r.pl.marks.contains(&Mark::Dance));

        r.act(Who::Sigrun, Arrive);
        assert_eq!(r.q, Quest::AtHill);
        assert_eq!(r.act(Who::Sigrun, Accept), Mode::Talk(Who::Sigrun, 0));
        r.act(Who::Sigrun, Laundry);
        assert_eq!(r.q, Quest::Done);
        assert!(r.pl.marks.contains(&Mark::Laundry));
        assert_eq!(r.pl.bag.count(Item::PumpController), 0);
        let xp = r.pl.xp;
        r.act(Who::Sigrun, HandOver);
        assert_eq!(r.pl.xp, xp);
        assert_eq!(r.pl.bag.count(Item::Rifle), 1);
        assert!(r.goals().is_empty());
    }

    #[test]
    fn missing_parts_and_refused_packages() {
        use Act::*;
        let mut r = Run::new();
        r.act(Who::Isleifur, Seek);
        r.pl.bag.add(Item::AtomClock, 1);
        r.act(Who::Isleifur, Launch);
        assert_eq!(r.pl.bag.count(Item::AtomClock), 1);
        assert_eq!(r.m, Machine::Seeking);
        assert_eq!(r.goals().len(), 3);

        r.act(Who::Lulli, Courier);
        r.act(Who::Lulli, Courier);
        assert_eq!(r.pl.bag.count(Item::Cocaine), 3);
        assert!(!r.offers(Who::Settler(1), 0, Go(OFFER)));
        r.act(Who::Sigrun, Deliver);
        r.act(Who::Sigrun, Deliver);
        assert_eq!(r.pl.bag.count(Item::Cocaine), 2);
        r.act(HELGI.0, Refuse);
        r.act(Who::Geiri, Deliver);
        assert_eq!(waiting(&r.pl.marks), 0);
        assert_eq!(delivered(&r.pl.marks), 2);
        assert!(r.offers(Who::Lulli, 0, Collect));
        r.act(Who::Lulli, Collect);
        r.act(Who::Lulli, Collect);
        assert_eq!(r.pl.bag.count(Item::Krona), 100);
        assert_eq!(r.pl.bag.count(Item::Cocaine), 0);
        assert!(!delivering(&r.pl.marks));
    }

    #[test]
    fn death_before_during_or_after_the_round() {
        use Act::*;
        let city = crate::world::make().0;
        for stage in 0..=5 {
            let mut r = Run {
                pl: Player::new(&city),
                q: Quest::Done,
                m: Machine::Unmet,
                rig: Rig::default(),
                log: Log::default(),
            };
            if stage > 0 {
                r.act(Who::Lulli, Courier);
                for stop in ROUND.iter().take(stage - 1) {
                    r.act(stop.who, Deliver);
                }
            }
            if stage == 5 {
                r.act(Who::Lulli, Collect);
            }
            r.pl.fell(crate::npc::Kind::Survivor(Who::Lulli), &mut r.log);
            if stage == 0 || stage == 5 {
                // No customer list without an agreement, and no second
                // ending for a job that has already been paid for.
                assert!(!delivering(&r.pl.marks));
                assert!(r.goals().is_empty());
                for stop in &ROUND {
                    assert!(!r.offers(stop.who, 0, Go(OFFER)));
                }
                assert!(!r.offers(Who::Sigrun, 0, Go(35)));
                if stage == 0 {
                    assert!(!journal(r.q, r.m, &r.pl.marks, &r.pl.bag).to_lowercase().contains("heimsending"));
                    r.act(Who::Lulli, Courier);
                    assert!(!round_started(&r.pl.marks));
                    assert_eq!(r.pl.bag.count(Item::Cocaine), 0);
                } else {
                    assert_eq!(r.pl.bag.count(Item::Krona), 150);
                    assert!(r.pl.marks.contains(&Mark::Paid));
                }
                continue;
            }
            assert!(delivering(&r.pl.marks));
            let n = r.pl.bag.count(Item::Cocaine);
            if n > 0 {
                r.pl.bag.take(Item::Cocaine, n);
            }
            for stop in &ROUND {
                if !stop.settled(&r.pl.marks) {
                    assert!(r.offers(stop.who, 0, Go(OFFER)));
                    assert!(r.offers(stop.who, OFFER, Refuse));
                    assert!(!r.offers(stop.who, OFFER, Deliver));
                    r.act(stop.who, Refuse);
                }
            }
            assert_eq!(r.goals(), vec![(CLOSE.to_string(), "Hallgrímskirkja")]);
            assert!(r.offers(Who::Sigrun, 0, Go(35)));
            r.act(Who::Sigrun, CloseBooks);
            let xp = r.pl.xp;
            r.act(Who::Sigrun, CloseBooks);
            assert_eq!(r.pl.xp, xp);
            assert!(r.goals().is_empty());
        }
    }

    #[test]
    fn discoveries_and_the_whale() {
        use Act::*;
        let mut r = Run::new();
        let before = r.pl.bag.count(Item::RadFlush);
        r.act(Who::Otto, TellOtto);
        assert_eq!(r.pl.bag.count(Item::RadFlush), before);
        r.pl.marks.insert(Mark::Beside);
        assert!(r.offers(Who::Otto, 0, Go(4)));
        r.act(Who::Otto, TellOtto);
        r.act(Who::Otto, TellOtto);
        assert_eq!(r.pl.bag.count(Item::RadFlush), before + 2);
        assert!(!r.offers(Who::Otto, 0, Go(4)));

        r.act(Who::Geiri, AskTeacher);
        r.q = Quest::GetController;
        assert!(r.offers(Who::Sigrun, 12, Go(15)));
        r.act(Who::Sigrun, Go(15));
        assert!(r.offers(Who::Geiri, 0, Go(7)));
        r.act(Who::Geiri, AnswerGeiri);
        assert!(r.pl.marks.contains(&Mark::Teacher));
    }

    #[test]
    fn every_node_fits_and_has_an_exit() {
        use Mark::*;
        let people = [
            Who::Sigrun, Who::Bjarki, Who::Una, Who::Stella, Who::Gunnar, Who::Ragna,
            Who::Otto, Who::Disa, Who::Kari, Who::Isleifur, Who::Marteinn, Who::Halldor,
            Who::Hekla, Who::Thordis, Who::Lulli, Who::Geiri, Who::Suit(0), Who::Suit(1),
            Who::Bot(crate::robots::Bot::PLAIN), HELGI.0,
        ];
        let states = [
            (Quest::FindHill, Machine::Unmet, vec![]),
            (Quest::AtHill, Machine::Seeking, vec![Courier, Whale]),
            (Quest::GetController, Machine::Seeking, vec![Record, Welcome, Beside, Whale, Asked]),
            (Quest::Done, Machine::Gone, vec![Record, Played, Beside, Third, Sigrun, Helgi, Geiri, Courier]),
            (Quest::FindHill, Machine::Unmet, vec![LulliDead]),
            (Quest::Done, Machine::Seeking, vec![Record, Dance, Laundry, Courier, LulliDead, Whale, Asked]),
            (Quest::Done, Machine::Gone, vec![Record, Dance, Heard, Courier, NoSigrun, NoHelgi, NoGeiri, LulliDead, Teacher, Whale]),
            (Quest::Done, Machine::Gone, vec![Record, Dance, Paid, Courier, Sigrun, Helgi, Geiri]),
        ];
        for (q, m, state) in states {
            let marks = Marks::from_iter(state);
            for full in [false, true] {
                let mut bag = Bag::default();
                if full {
                    for (i, _) in PARTS {
                        bag.add(i, 1);
                    }
                    for i in [Item::Record, Item::Ticket, Item::PumpController, Item::Cocaine] {
                        bag.add(i, 1);
                    }
                }
                for who in people.into_iter().chain((0..40).map(Who::Settler)) {
                    let mut todo = vec![0, 10, 20];
                    if stop(who).is_some() {
                        todo.extend([OFFER, THANKS, REFUSED, 33]);
                    }
                    match who {
                        Who::Sigrun => todo.extend([9, 10, 12, 15, 19, 35, 36]),
                        Who::Marteinn => todo.extend([5, 8, 14, 15]),
                        Who::Geiri => todo.extend([7, 8]),
                        Who::Isleifur => todo.extend([5, 7]),
                        Who::Lulli => todo.push(7),
                        Who::Otto => todo.push(5),
                        _ => {}
                    }
                    let mut seen = BTreeSet::new();
                    while let Some(n) = todo.pop() {
                        if !seen.insert(n) {
                            continue;
                        }
                        let (s, a) = line(who, n, q, m, &marks, &bag);
                        assert!(!s.is_empty() && s.chars().count() <= 330, "{who:?} {n}: {} {s}", s.chars().count());
                        assert!((1..=6).contains(&a.len()), "{who:?} {n}: {a:?}");
                        assert!(a.iter().any(|(_, act)| matches!(act, Act::Bye)), "{who:?} {n} has no exit");
                        assert_eq!((s, a.clone()), line(who, n, q, m, &marks, &bag));
                        for (text, act) in a {
                            assert!(!text.is_empty() && text.chars().count() <= 60, "{who:?} {n}: {text}");
                            if let Act::Go(next) = act {
                                todo.push(next);
                            }
                        }
                    }
                }
            }
        }
    }
}
