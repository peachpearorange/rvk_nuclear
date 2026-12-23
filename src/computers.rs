//! What is still on the screens, and on the disks: what went on in these places before, and in the last days.
use crate::city::{Building, Rng};
use crate::player::Mode;
use crate::prelude::*;

/// Middle of the screen on the model "terminal", and half its size.
pub const SCREEN: (Vec3, Vec2) = (Vec3::new(0.0, 0.258, 0.1525), Vec2::new(0.132, 0.097));
/// The computer you lean in to read.
#[derive(Default)]
pub struct Desk {
    /// Where it stands, and the way its screen faces.
    pub at: Vec3,
    pub yaw: f32,
    /// 0 where you stand, 1 right in front of the screen.
    pub up: f32,
    /// What it shows, also while you step back.
    pub page: Mode,
}
impl Desk {
    pub fn step(&mut self, mode: Mode, dt: f32) {
        let open = matches!(mode, Mode::Computer(..));
        if open {
            self.page = mode;
        }
        self.up = (self.up + dt / if open { 0.4 } else { -0.4 }).clamp(0.0, 1.0);
    }
    /// 0 to 1, starting and stopping gently.
    pub fn near(&self) -> f32 {
        self.up * self.up * (3.0 - 2.0 * self.up)
    }
    /// From the model to the world.
    pub fn place(&self) -> Mat4 {
        Mat4::from_rotation_translation(Quat::from_rotation_y(self.yaw), self.at)
    }
    /// How far from the screen it fills the view, with a little of its frame.
    pub fn reach(fov: f32, aspect: f32) -> f32 {
        SCREEN.1.y.max(SCREEN.1.x / aspect) * 1.25 / (fov / 2.0).tan()
    }
    /// Eye and turn between where you stand and right in front of the screen.
    pub fn view(&self, eye: Vec3, turn: Quat, fov: f32, aspect: f32) -> (Vec3, Quat) {
        let to = self.place().transform_point3(SCREEN.0 + Vec3::Z * Self::reach(fov, aspect));
        (eye.lerp(to, self.near()), turn.slerp(Quat::from_rotation_y(self.yaw), self.near()))
    }
}

pub struct Page {
    /// Use of the building, or the name of one in particular. Empty fits anywhere.
    place: &'static str,
    pub title: &'static str,
    pub body: &'static str,
}
const fn p(place: &'static str, title: &'static str, body: &'static str) -> Page {
    Page { place, title, body }
}
/// Saved games know pages and disks by number, so new ones go at the end.
pub const PAGES: &[Page] = &[
    p("home", "HEIMILISBÓKHALD", "Rafmagn .......... greitt\nHiti ............. greitt\nSkóladót ......... 4.200\nDósamatur ........ 61.000\nDósamatur ........ 88.000\nDósamatur ........ 140.000\n\nAths.: Hún heldur að ég sé að missa vitið. Hún má halda það, ef hún borðar."),
    p("home", "BRÉF, EKKI SENT", "Elsku mamma.\n\nVið fórum ekki í bústaðinn. Vegurinn er fullur og krakkarnir sofna best heima. Það er svo stillt veður. Allir nágrannarnir eru úti í garði að horfa í suður.\n\nÉg hringi þegar línurnar"),
    p("home", "VEÐURDAGBÓK ÁHUGAMANNS", "Dagur 1. Hiti 4 stig. Skýjað. Ský af rangri tegund.\nDagur 2. Hiti -3. Svört úrkoma, 11 mm.\nDagur 3. Hiti -9. Mælirinn á svölunum tifar og hann á ekki að geta tifað.\nDagur 9. Hiti -22. Það er júlí."),
    p("office", "FUNDARGERÐ NR. 212", "1. Kaffivélin á þriðju hæð er enn biluð.\n2. Almannavarnir biðja um lista yfir kjallara. Enginn bauð sig fram.\n3. Önnur mál: Má fara fyrr heim á föstudag ef flauturnar fara?\n\nSamþykkt með öllum greiddum atkvæðum."),
    p("office", "TÖLVUPÓSTUR: INNHÓLF (1)", "Til: Allra starfsmanna\nEfni: Æfingin í dag\n\nÞetta er EKKI æfingin í dag. Æfingin er á fimmtudag. Farið niður. Ekki taka lyftuna. Ekki bíða eftir yfirmanni ykkar, ég er farin.\n\nKv., mannauðsdeild"),
    p("office", "SKJALAVARSLA: STAÐA", "Afritun hafin ......... 08:55\nAfritað á disklinga ... 4 af 5.112\nAfritun stöðvuð ....... 09:31\n\nÞað sem er ekki á disklingi er ekki til. Takið disklingana með ykkur. Einhver verður að muna að við gerðum þetta allt saman mjög skipulega."),
    p("school", "MÆTINGASKRÁ 7. BEKKJAR", "Mánudagur ....... 24 af 25\nÞriðjudagur ..... 19 af 25\nMiðvikudagur .... 8 af 25\nFimmtudagur ..... 25 af 25\n\nÞau komu öll á fimmtudaginn. Kjallarinn hér er betri en heima hjá þeim og það vissu foreldrarnir. Við lásum framhaldssöguna til enda og byrjuðum svo aftur."),
    p("school", "RITGERÐ: BORGIN MÍN", "Borgin mín er lítil og það er alltaf rok. Þegar ég verð stór ætla ég að eiga heima í turninum á Hallgrímskirkju og passa klukkurnar.\n\nEinkunn: 9. Falleg ritgerð. Mundu eftir ypsiloni."),
    p("school", "TILRAUN 6: ÓNÝTT SÝNI", "Köngulærnar í búri 3 átu fóðrið, svo búrið, svo köngulærnar í búri 4.\n\nÞær vaxa í myrkri og þær liggja hreyfingarlausar vikum saman. Þær vakna við fótatak.\n\nEkki ganga um gólf. Ekki ganga um gólf."),
    p("police", "DAGBÓK VARÐSTJÓRA", "13:10 Ölvaður maður segir að himinninn sé „vitlaus á litinn“. Ekið heim.\n13:40 Annar maður, sama kvörtun. Allsgáður.\n14:05 Ég fór út og gáði.\n14:06 Opnaði vopnaskápinn og lét lyklana á borðið. Hver sem les þetta: gjörðu svo vel."),
    p("police", "HANDTÖKUSKÝRSLA, SÍÐASTA", "Sakborningur braust inn í apótek og stal öllu joðinu.\n\nHann stóð svo á Lækjartorgi og gaf það börnum.\n\nMálinu er lokið. Ég skrifa undir þetta sjálfur."),
    p("medical", "LEGUDEILD: SKRÁ", "Rúm 1: brunasár. Rúm 2: brunasár. Rúm 3: hefur ekki sofið í átta daga og er ekki þreyttur.\n\nRúm 3: hárlaus, enginn púls, biður um vatn.\nRúm 3: fluttur í kjallarann.\nRúm 3: Við erum hætt að fara niður í kjallarann."),
    p("medical", "LYFJABIRGÐIR", "Joð ............. 0\nMorfín .......... 0\nSáraumbúðir ..... 12\nPlástrar m. risaeðlum ... 4.000\n\nVið notuðum risaeðlurnar. Allir báðu um græna."),
    p("church", "SÓKNARSKRÁ", "Skírnir ......... 2\nGiftingar ....... 31, allar í gær\nJarðarfarir ..... sjá aðra skrá\n\nFólk sem hefur ekki komið hingað í þrjátíu ár spyr hvort það megi sitja. Ég segi að stólarnir hafi verið til þess."),
    p("hotel", "MÓTTAKA: SKILABOÐ TIL GESTA", "Kæru gestir. Öllu flugi hefur verið aflýst. Morgunmatur er til kl. 10.\n\nKæru gestir. Morgunmatur er það sem þið finnið.\n\nHerbergi 304 er laust. Enginn á að opna herbergi 302. Það sem er þar inni sefur og það má sofa áfram."),
    p("hotel", "UMSAGNIR", "* * * * *  Frábært útsýni!\n* * * *    Góð staðsetning, þunnir veggir.\n* * *      Bað um vakningu kl. 9. Fékk hana.\n*          Enginn í móttökunni. Engin móttaka."),
    p("shop", "SÖLUSKÝRSLA DAGSINS", "Rafhlöður ....... uppselt\nKerti ........... uppselt\nVatn ............ uppselt\nSólgleraugu ..... uppselt (?)\n\nKl. 11 hætti ég að rukka. Kl. 12 komu sumir aftur og borguðu samt."),
    p("shop", "PÖNTUNARKERFI", "Pöntun 8871: STAÐFEST\nAfhending: á morgun\n\nPöntun 8871: SEINKAR\nAfhending: á morgun\n\nPöntun 8871: SEINKAR\nAfhending: á morgun\n\n(11.323 eins færslur)"),
    p("food", "MATSEÐILL VIKUNNAR", "Mán: plokkfiskur\nÞri: kjötsúpa\nMið: súpa\nFim: heitt vatn\nFös: Lok lok og læs.\n\nBúrið er á bak við frystinn. Lyklinum henti ég, því fólk var farið að horfa á lykilinn."),
    p("bar", "BARREIKNINGUR, BORÐ 6", "4 bjórar\n4 bjórar\n4 bjórar\n1 vatnsglas\n4 landar, í boði hússins\n4 landar, í boði hússins\n\nÞeir sungu þegar glugginn fór. Þeir voru ekki góðir, en þeir kunnu öll erindin."),
    p("workshop", "VERKBEIÐNIR", "#41 Bremsur. Lokið.\n#42 Púst. Lokið.\n#43 Viðskiptavinur vill blýplötur í allar hurðir. Lokið.\n#44 Sama. Lokið.\n#45 Sama. Blýið er búið.\n#46 Viðskiptavinur vill bara fylla á tankinn og komast norður. Ekkert rukkað."),
    p("workshop", "VÉLMENNI 7: VILLUBOÐ", "SKYNJARI: engin umferð um hlið.\nSKYNJARI: engin umferð um hlið.\nSPURNING TIL STJÓRNANDA: Á að halda vörð áfram?\nEKKERT SVAR.\nTÚLKAÐ SEM: já."),
    p("", "KERFI RÆST ÚR DVALA", "Síðasta innskráning: fyrir 11.314 dögum.\n\nVelkomin aftur!\n\nÞú átt 1 nýja uppfærslu."),
    // Places everybody knew.
    p("Alþingishúsið", "ÞINGFUNDUR, SÍÐASTA RÆÐA", "Forseti (hringir bjöllu): Ég bið um hljóð í salnum.\n\nForseti: Ég bið um hljóð úti.\n\nForseti: Gert verður hlé á þessum fundi. Fundinum er ekki slitið. Ég vil að það sé bókað að honum var aldrei slitið."),
    p("Seðlabanki Íslands", "GULLFORÐI: STAÐA", "Gull í hvelfingu ........ 0 kg\nNiðursuðudósir ......... 9 tonn\n\nSkiptin fóru fram í nótt og þóttu hagstæð. Dósin er nú gjaldmiðill. Gengi hennar er ein dós."),
    p("Þjóðleikhúsið", "SÝNINGARSTJÓRI: KVÖLDSKÝRSLA", "Salur: 11 manns.\nLeikið var til enda. Í þriðja þætti fór rafmagnið og áhorfendur héldu á kertum.\n\nKlappað í níu mínútur. Enginn vildi vera sá sem hætti fyrst, því þá þurfti að fara út."),
    p("Menntaskólinn í Reykjavík", "STÚDENTSPRÓF Í SÖGU", "1. Nefnið þrjár orsakir stríðsins. (20%)\n2. Nefnið eina góða. (80%)\n\nPrófinu lauk kl. 11:02. Enginn skilaði spurningu 2. Allir fengu tíu."),
    p("Hegningarhúsið", "FANGASKRÁ", "Klefi 1: laus\nKlefi 2: laus\nKlefi 3: laus\nKlefi 4: vill ekki fara. Segir að veggirnir séu þykkir. Hann hefur rétt fyrir sér. Við fluttum inn í klefa 1 til 3."),
    p("Þjóðminjasafn Íslands", "SAFNKOSTUR: VIÐBÓT", "Nr. 88.401: Farsími. Tilgangur óviss.\nNr. 88.402: Bíllykill. Tilgangur óviss.\nNr. 88.403: Miði í bíó, ónotaður.\n\nVið skráum þetta núna, meðan einhver man til hvers þetta var."),
    p("Þjóðskjalasafnið", "LEITARVÉL SKJALASAFNS", "LEITARORÐ: hvernig byrjaði þetta\nNIÐURSTÖÐUR: 0\n\nLEITARORÐ: hver byrjaði\nNIÐURSTÖÐUR: 0\n\nLEITARORÐ: undirbúningur\nNIÐURSTÖÐUR: 41.206 skjöl, öll frá því í fyrra"),
    p("Háskólabíó", "SÝNINGARTÍMAR", "Salur 1: 17:00, 20:00\nSalur 2: 20:00, 22:30\n\nSalur 1 er gluggalaus og fullur af fólki. Við sýnum sömu gamanmyndina áttunda daginn í röð. Þau hlæja enn, á réttum stöðum."),
    p("Loftskeytastöð", "HLUSTUN: SÍÐASTA NÓTT", "02:14 Eftirlitsstöð A svarar ekki.\n02:15 Eftirlitsstöð B svarar ekki.\n02:16 Óþekkt stöð telur niður. Rödd barns.\n02:17 Hún byrjar aftur á tíu.\n\nHún telur enn. Ég tek hana upp og sendi hana ekki áfram."),
    p("Safnahúsið", "HLJÓÐRITASAFN: PLATA 5", "Upptökutæki Flugturnsins er bilað. Við tökum upp fyrir þau í gegnum símalínu á meðan.\n\nAuðar plötur eru búnar. Ég skar þetta yfir plötu 5 úr lánssetti sem var hér í viðgerð. Eigandinn skilur það vonandi.\n\n„... Flug 14, þú ert næst inn. Vindur hægur, skyggni gott. Þetta er fallegur dagur. Flug 14, bíddu aðeins.“\n\nLínan þagnaði þar. Ég lét plötuna klárast."),
    p("Sundhöll Reykjavíkur", "LAUGARVÖRÐUR: DAGBÓK", "Hiti í laug ........ 38 stig\nHiti í potti ....... 84 stig (lokaður)\n\nFólk kemur enn á morgnana og situr á bakkanum með fæturna ofan í. Enginn syndir. Ég þarf ekki að blása í flautuna lengur. Það hleypur enginn."),
    p("Þjóðarbókhlaðan", "ÚTLÁN: YFIRLIT", "Bækur í útláni ..... 14.209\nBækur í vanskilum .. 14.209\n\nEf þið þurfið að brenna bækur til að halda á ykkur hita, byrjið á lögfræðinni. Ljóðin brenna of hratt."),
    p("Rúgbrauðsgerðin", "FRAMLEIÐSLUSKRÁ", "Ofn 1 .............. slökkt\nOfn 2 .............. slökkt\nGólf í pökkunarsal . 95 stig\n\nVið þurfum ekki rafmagn lengur. Deigið fer beint á gólfið í horninu og bakast á tólf tímum. Það tifar aðeins í skorpunni, en brauðið geymist endalaust."),
    p("Dómkirkjan", "MINNISBLAÐ PRESTS", "Þakið hélt en rúðurnar fóru. Það snjóar á altarið.\n\nKlukkan í turninum stöðvaðist fyrsta daginn. Í fyrrakvöld sló hún þrettán högg. Það er enginn kólfur í henni lengur, svo ég fór ekki upp að gá."),
    p("Tollhúsið", "ÓAFGREIDDAR SENDINGAR", "Gámur 402: 800 kassar af jólaskrauti\nGámur 403: varahlutir í dráttarvélar\nGámur 404: 12.000 plastflautur\n\nVið opnuðum allt í leit að mat. Það var enginn matur. Ef einhvern vantar glimmer eða kúplingu í Ferguson er nóg til."),
    p("Reykjavikurapótek", "AFGREIÐSLUKERFI", "Síðasta sala: hóstasaft (1), teygjubindi (2)\n\nÞau brutu rúðuna til að ná í verkjalyfin og skildu allt hitt eftir. Hér eru fjögur hundruð glös af lýsi sem enginn vill. Ég tek eina skeið á morgnana, til að muna bragðið af fiski sem lýsir ekki."),
    p("Hæstiréttur Íslands", "DÓMABÓK, SÍÐASTA MÁL", "Ákæruvaldið gegn veðrinu.\n\nVeðrið mætti ekki. Dómarar voru tveir og annar þeirra var húsvörðurinn, því hann fann skikkjuna.\n\nMálinu er vísað frá. Húsinu er lokað vegna dragsúgs."),
    // Their numbers are looked up by `filed`.
    p(crate::cellars::FILE, "FUNDARGERÐ, FIMMTUDAGUR", "Mætt í kjallarann hjá mér hér í miðbænum: ég, Addý og Sturla.\n\nAddý kom með kleinur úr Vesturbænum. Hún vill að vélmennið sitt geti spilað á harmonikku. Algjör óþarfi. Mitt á bara að ryksuga og þegja.\n\nSturla mætti seint úr Hlíðunum. Hann er enn að troða stríðsforritum í gamla þjónustudollu. Ég sagði honum að slaka á. Hann hlustaði ekki, frekar en fyrri daginn.\n\nNæsti fundur hjá Addý, ef heimurinn stendur enn.\n\nHreinn"),
    p(crate::cellars::FILE, "DAGBÓK ADDÝJAR", "Gormur tók fyrstu skrefin í dag. Hann braut stólinn í leiðinni og bað stólinn afsökunar. Hann verður góður félagsskapur þegar gigtin versnar.\n\nHreinn hringdi úr miðbænum. Hann skilur ekki af hverju ég vil hafa sál í blikkinu. Kjallarinn hans er eins og skurðstofa.\n\nÉg hef meiri áhyggjur af Sturlu. Kjallarinn hans í Hlíðunum er orðinn að byrgi. Hann bauð mér inn um daginn en ég þorði varla niður stigann."),
    p(crate::cellars::FILE, "ÖRYGGISYFIRLIT STURLU", "Fréttirnar versna. Fólk er fífl.\n\nFimmtudagsklúbburinn skilur þetta ekki. Hreinn situr í miðbænum og pússar tannhjól. Addý prjónar trefla á hrúgaldið sitt vestur í bæ. Þau halda að þetta sé leikur.\n\nÉg hef uppfært Vörðinn. Tók úr honum kaffikönnuna og setti naglabyssu í hægri handlegginn. Hann þekkir bara mína rödd núna.\n\nEf allt fer til fjandans verður þessi kjallari kastali. Það kemst enginn inn."),
];
pub const DISKS: &[Page] = &[
    p("home", "BARNAMYNDIR 1-40", "MYND01  afmæli\nMYND02  afmæli, kakan dottin\nMYND17  fyrsti skóladagur\nMYND40  tekin út um gluggann. Himinninn er hvítur. Yfirlýst, segir forritið. Reyna aftur?"),
    p("home", "UPPSKRIFTIR ÖMMU", "FLATKÖKUR: rúgmjöl, heitt vatn, salt. Brenna örlítið.\n\nEf það er ekki til rúgmjöl: fífurót.\nEf það er ekki til vatn: snjór, en bara neðan úr skaflinum.\n\nHún skrifaði þetta árið 1961. Hún vissi eitthvað."),
    p("office", "TRÚNAÐARMÁL: KJALLARAR", "Skýli undir Landakoti: rými fyrir 60. Loftsía dugir í 30 ár.\nSkýli undir Arnarhóli: ekki klárað.\nSkýli undir Tjörn: lekur.\n\nHlutfall íbúa sem kemst fyrir: 0,04%. Mælt er með að þessi tala fari ekki lengra en á þennan diskling."),
    p("office", "BAKTRYGGING", "Skilmálar, 14. gr.: Tjón af völdum kjarnorku er undanskilið.\n\n(neðst, handskrifað inn í skjalið) Ég samdi 14. grein. Mér þykir það leitt."),
    p("school", "RANNSÓKN: BJÖLLUR OG GEISLUN", "Carabus, járnsmiður. Þolir 200 sinnum meira en maður.\n\n6. vika: 4 cm. 12. vika: 19 cm. Þær sofa undir gólffjölum og éta hvað sem hreyfist fyrir ofan þær.\n\nVeikleiki: enginn. Nei, þær eru ekki fljótar. Hlaupið."),
    p("school", "LEIKRIT 5. BEKKJAR", "Persónur: SÓLIN, TVEIR HRAFNAR, SPRENGJAN (Matthías).\n\nSPRENGJAN: Ég er komin!\nHRAFN 1: Það bað enginn um þig.\nSPRENGJAN: Ó. (fer)\n\nTJALDIÐ"),
    p("police", "UPPTAKA ÚR SÍMAVERI", "- Neyðarlínan.\n- Hæ. Það er ekkert að. Mig langaði bara að heyra hvort einhver svaraði.\n- Ég er hér.\n- Hvað ertu þarna lengi?\n- Þangað til enginn hringir."),
    p("medical", "SJÚKDÓMSLÝSING: DRAUGUR", "1. stig: hiti, hárlos.\n2. stig: ró.\n3. stig: hjartað stöðvast. Sjúklingur kvartar ekki yfir því.\n4. stig: liggur kyrr, stundum árum saman, þar til einhver kemur inn.\n\nVið köllum þetta ekki svefn. Þau vita af þér."),
    p("church", "ORGELNÓTUR, SKRÁ 3", "Forspil að messu sem var ekki haldin.\n\nLeikið hægt. Leikið fyrir tóma kirkju ef þarf. Kirkjan er ekki tóm meðan leikið er."),
    p("hotel", "GESTABÓK, AFRIT", "„Við komum til að sjá norðurljósin. Þau voru rauð og þau fóru ekki.“\n\n„Takk fyrir teppin.“\n\n„Fjölskyldan í 210 fór fótgangandi í átt að Kjalarnesi. Ef einhver spyr eftir okkur, þá erum við þar.“"),
    p("shop", "PLÖTULISTI", "Fjórar plötur í láni, aldrei skilað.\nLánþegi: skýlið undir Landakoti.\n\nSekt til þessa: 31 ár x 365 dagar x 50 krónur."),
    p("bar", "TEXTI VIÐ LAG SEM VANTAR", "Þótt ljósin slokkni eitt og eitt\nog enginn sé að telja,\nþá sit ég hér og segi neitt\nog syng það sem þú velur."),
    p("workshop", "TEIKNING: BRYNJA, 3. ÚTGÁFA", "Þyngd: 210 kg. Lyftir sér sjálf ef rafhlaðan heldur.\nVörn: allt sem við áttum til að skjóta á hana.\n\nTvær smíðaðar. Önnur fór út um hliðið sama dag og við vitum ekki hver er í henni."),
    p("", "ÓMERKTUR DISKLINGUR", "10 PRENTA \"ER EINHVER ÞARNA\"\n20 BÍÐA\n30 FARA Í 10\n\nKeyrt 9.803.117 sinnum."),
    p("", "STILLINGAR. EKKI EYÐA!", "Einhver eyddi þeim."),
    p("home", "SKÁKFORRIT 2.0", "1. e4 e5\n2. Rf3 Rc6\n3. Bb5 a6\n\nLEIKUR 44: TÖLVAN HUGSAR.\nLiðinn tími: 11.314 dagar.\n\nViltu bjóða jafntefli? (J/N)"),
    p("office", "LAUNAKEYRSLA: JÚLÍ", "Starfsmaður ........ 0041\nÚtborgað ........... 412.000\nOrlofsréttur ....... 24 dagar\n\n(athugasemd) Ég keyrði þetta á réttum tíma. Enginn banki svaraði, en bókhaldið stemmir upp á krónu."),
    p("medical", "RÖNTGENMYND 09", "Sjúklingur: óþekktur. Kom gangandi úr Vatnsmýrinni.\n\nMyndin er alveg hvít. Tækið er ekki bilað. Það var ekki búið að kveikja á því.\n\nHann bað um plástur á vísifingur og fór."),
];

/// The page on the screen in a robot maker's cellar.
pub fn filed(n: usize) -> usize {
    (0..PAGES.len()).filter(|&i| PAGES[i].place == crate::cellars::FILE).nth(n).expect("page")
}
/// Something that belongs in this building: its own page if it has one, unless `again`.
fn pick(all: &[Page], b: &Building, again: bool, r: &mut Rng) -> usize {
    let fits = |f: &dyn Fn(&str) -> bool| (0..all.len()).filter(|&i| f(all[i].place)).collect::<Vec<_>>();
    let own = fits(&|p| b.name.as_deref() == Some(p));
    if !own.is_empty() && !again {
        return own[0];
    }
    let usual = fits(&|p| p == b.usage);
    let any = fits(&|p| p.is_empty());
    let odd = usual.is_empty() || r.chance(0.12);
    *r.pick(if odd { &any } else { &usual })
}
pub fn page(b: &Building, again: bool, r: &mut Rng) -> usize {
    pick(PAGES, b, again, r)
}
/// Disks travel: one in four came from somewhere else.
pub fn disk(b: &Building, r: &mut Rng) -> usize {
    if r.chance(0.25) { (r.u() % DISKS.len() as u64) as usize } else { pick(DISKS, b, true, r) }
}
/// Is there something on this building in particular?
pub fn known(b: &Building) -> bool {
    PAGES.iter().any(|p| !p.place.is_empty() && b.name.as_deref() == Some(p.place))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;
    #[test]
    fn every_page_has_a_place() {
        let city = City::load();
        for p in PAGES.iter().chain(DISKS) {
            assert!(p.place.is_empty() || p.place == crate::cellars::FILE || city.buildings.iter().any(|b| b.usage == p.place || b.name.as_deref() == Some(p.place)), "{}", p.place);
            // It must all fit on the screen.
            let lines: usize = p.body.split('\n').map(|l| 1 + l.chars().count() / 62).sum();
            assert!(lines <= 16, "{}: {lines} lines", p.title);
        }
    }
}
