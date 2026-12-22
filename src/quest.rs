//! The one quest and everyone's lines.
use crate::items::*;
use crate::npc::Who;
use crate::player::*;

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
    Heal,
    Decontaminate,
}

impl Quest {
    pub fn objective(self, bag: &Bag) -> &'static str {
        match self {
            Quest::FindHill => "Finndu fólkið í Hallgrímskirkju",
            Quest::GetController if bag.count(Item::PumpController) > 0 => "Færðu Sigrúnu dælustýringuna",
            Quest::GetController => "Finndu dælustýringu í Hörpu",
            Quest::Done => "",
        }
    }
    /// Place name the compass points at.
    pub fn marker(self, bag: &Bag) -> Option<&'static str> {
        match self {
            Quest::FindHill => Some("Hallgrímskirkja"),
            Quest::GetController if bag.count(Item::PumpController) > 0 => Some("Hallgrímskirkja"),
            Quest::GetController => Some("Harpa"),
            Quest::Done => None,
        }
    }
}

pub fn line(who: Who, node: u32, q: Quest, bag: &Bag) -> (&'static str, Vec<(&'static str, Act)>) {
    use Act::*;
    match (who, node) {
        (Who::Sigrun, 0) => match q {
            Quest::FindHill => (
                "Ekki ertu frá þeim á Austurvelli, þá hefðirðu komið inn skjótandi. Undan Landakoti? Við héldum að það skýli væri gröf. Sestu. Veggirnir eru þykkir og rykið heldur sig úti, að mestu.",
                vec![("Hvað kom fyrir borgina?", Go(1)), ("Þú lítur út fyrir að vanta eitthvað.", Go(2)), ("Bless.", Bye)],
            ),
            Quest::GetController if bag.count(Item::PumpController) > 0 => ("Er þetta það sem ég held að það sé?", vec![("Ein dælustýring. Varla sviðin.", HandOver), ("Ekki strax.", Bye)]),
            Quest::GetController => ("Vélarrýmið í Hörpu, niðri við höfn. Varaðu þig á varðvélmennunum, þau halda enn að það sé frumsýningarkvöld.", vec![("Hvað kom fyrir borgina?", Go(1)), ("Ég er að vinna í því.", Bye)]),
            Quest::Done => ("Finnurðu þetta? Gólfið er volgt. Í fyrsta sinn í níu vetur. Þú átt rúm hér svo lengi sem hér er til.", vec![("Hvað kom fyrir borgina?", Go(1)), ("Bless.", Bye)]),
        },
        (Who::Sigrun, 1) => (
            "Ein sprengja, á flugvöllinn. Fimmtán kílótonn, giskar Bjarki á, miðað við stærðina á holunni. Hæðin tók það versta af Laugaveginum. Allt sunnan við Tjörnina bara... lagðist niður. Svo snerist vindurinn og það rigndi svörtu yfir Hlíðarnar í tvo daga.",
            vec![("Hver myndi sprengja Reykjavík?", Go(3)), ("Aftur að hinu.", Go(0))],
        ),
        (Who::Sigrun, 2) => (
            "Hita. Borholan undir okkur er ennþá níutíu gráður, en dælustýringin brann yfir. Í vélarrýminu í Hörpu er alveg eins stýring. Komdu með hana og þú færð riffilinn hans pabba. Ég er orðin of gömul til að hitta neitt.",
            vec![("Ég næ í hana.", Accept), ("Leyfðu mér að hugsa málið.", Bye)],
        ),
        (Who::Sigrun, _) => (
            "Enginn. Allir. Útvarpið sagði að þetta væru mistök, svo sagði útvarpið ekki neitt. Það skrýtna er að holan tifar hærra með hverju árinu. Ekki lægra. Hærra.",
            vec![("Aftur að hinu.", Go(0))],
        ),
        (Who::Bjarki, 0) => (
            "Bjarki. Ég var tannlæknir. Nú er ég spítalinn. Hvar er þér illt?",
            vec![("Tjaslaðu mér saman.", Heal), ("Ég lýsi í myrkri. (1 Geislaskol)", Decontaminate), ("Einhver ráð?", Go(1)), ("Hvergi. Bless.", Bye)],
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
            vec![("Hverjir eru Tollararnir?", Go(1)), ("Hvað er að fólkinu við holuna?", Go(2)), ("Af hverju að búa í bát sem getur ekki siglt?", Go(3)), ("Góðan byr.", Bye)],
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
            vec![("Af hverju að byggja í kringum sprengju?", Go(1)), ("Það eru tómar búðir út um alla borg.", Go(2)), ("Bara að skoða.", Bye)],
        ),
        (Who::Ragna, 1) => ("Af því að enginn rænir bæ með sprengju í. Tollararnir komu einu sinni, fjörutíu talsins. Ottó stóð uppi á henni með hamar og bað þá að fara. Þeir fóru.", vec![("Eitt enn.", Go(0))]),
        (Who::Ragna, _) => ("Það vorum við, fyrstu tíu árin. Fjórar fjölskyldur, eldur, þvottasnúra. Sumir veiktust. Sumir borguðu of seint. Þeir klóku komu hingað og tóku þakið með sér.", vec![("Eitt enn.", Go(0))]),
        (Who::Otto, 0) => ("Uss. Leggðu höndina á hana. Svona nú. Volg, ekki satt?", vec![("Mun hún springa?", Go(1)), ("Hvað þýðir NR 2?", Go(2)), ("Ég hef hendurnar bara hjá mér.", Bye)]),
        (Who::Otto, 1) => ("Ég var rafvirki. Ég hef tekið hlífina af. Það er engin kveikja í henni. Það er enginn staður fyrir kveikju í henni. Einhver lét þetta falla á okkur af mikilli vandvirkni, og þetta er ekki sprengja.", vec![("Hvað er þetta þá?", Go(3))]),
        (Who::Otto, 2) => ("Að það var til númer eitt. Þú hefur séð holuna. Ég hugsa oft um hver var að telja, og hversu langt var talið.", vec![("Hm.", Go(0))]),
        (Who::Otto, _) => ("Hún raular. Lágt, alla nóttina. Holan á flugvellinum raular líka. Ég hef staðið mitt á milli með lokuð augun. Þær skiptast á.", vec![("Ég ætti að fara.", Bye)]),
        (Who::Disa, 0) => (
            "Sestu hvar sem eitthvað heldur þér. Það er súpa. Það var súpa í gær. Ef þér blæðir, láttu blæða á dúkinn, hann má þurrka.",
            vec![("Geturðu tjaslað mér saman?", Heal), ("Eitthvað að frétta?", Go(1)), ("Ekkert fyrir mig.", Bye)],
        ),
        (Who::Disa, _) => ("Vélmennin í Hörpu eru byrjuð á nýrri dagskrá. Kári heyrði í þeim frá Sæbrautinni. Mahler, segir hann, og þau skilja eftir þagnir svo áheyrendur geti hóstað.", vec![("Gott hjá þeim.", Bye)]),
        (Who::Una, _) => (
            "Ljós, undir vatninu, á leið fyrir nesið. Stundvís eins og ferja. Og eina nóttina stoppuðu allir draugarnir í Hlíðunum og sneru að flugvellinum í klukkutíma. Eins og þeir væru að hlusta á predikun.",
            vec![("Ég læt þig í friði.", Bye)],
        ),
    }
}

/// Apply a dialogue choice.
pub fn choose(act: Act, who: Who, q: &mut Quest, pl: &mut Player, log: &mut Log) -> Mode {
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
            log.say("VERKEFNI LOKIÐ: Heitt vatn");
            return Mode::Talk(who, 0);
        }
        Act::Heal => {
            pl.hp = pl.max_hp();
            log.say("Búið er um sárin.");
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
    fn every_dialogue_can_end() {
        for who in [Who::Sigrun, Who::Bjarki, Who::Una, Who::Stella, Who::Gunnar, Who::Ragna, Who::Otto, Who::Disa, Who::Kari] {
            for q in [Quest::FindHill, Quest::GetController, Quest::Done] {
                let (mut seen, mut todo, mut ends) = (vec![], vec![0], false);
                while let Some(n) = todo.pop() {
                    if seen.contains(&n) {
                        continue;
                    }
                    seen.push(n);
                    for (_, a) in line(who, n, q, &Bag::default()).1 {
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
