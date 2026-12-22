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
            Quest::FindHill => "Find the people in Hallgrímskirkja",
            Quest::GetController if bag.count(Item::PumpController) > 0 => "Return the pump controller to Sigrún",
            Quest::GetController => "Find a pump controller in Harpa",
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
                "You're not one of Austurvöllur's lot, or you'd have come in shooting. From under Landakot? We thought that shelter was a tomb. Sit. The walls are thick and the dust stays outside, mostly.",
                vec![("What happened to the city?", Go(1)), ("You look like you need something.", Go(2)), ("Goodbye.", Bye)],
            ),
            Quest::GetController if bag.count(Item::PumpController) > 0 => ("Is that what I think it is?", vec![("One pump controller. Barely scorched.", HandOver), ("Not yet.", Bye)]),
            Quest::GetController => ("Harpa's plant room, down by the harbour. Mind the sentries, they still think it's opening night.", vec![("What happened to the city?", Go(1)), ("I'm on it.", Bye)]),
            Quest::Done => ("Feel that? The floor's warm. First time in nine winters. You've a bed here as long as there's a here.", vec![("What happened to the city?", Go(1)), ("Goodbye.", Bye)]),
        },
        (Who::Sigrun, 1) => (
            "One bomb, on the airport. Fifteen kilotons, Bjarki reckons, from the size of the hole. The hill took the worst of it for Laugavegur. Everything south of the pond just... lay down. Then the wind turned east and it rained black on Hlíðar for two days.",
            vec![("Who would bomb Reykjavík?", Go(3)), ("Back up a bit.", Go(0))],
        ),
        (Who::Sigrun, 2) => (
            "Heat. The borehole under us still runs at ninety degrees, but the pump controller burned out. Harpa has the same model in its plant room. Bring it and I'll give you my father's rifle. I'm too old to shoot straight.",
            vec![("I'll get it.", Accept), ("Let me think about it.", Bye)],
        ),
        (Who::Sigrun, _) => (
            "Nobody. Everybody. The radio said it was a mistake, then the radio said nothing. Funny thing is, the hole has been ticking louder every year. Not quieter. Louder.",
            vec![("Back up a bit.", Go(0))],
        ),
        (Who::Bjarki, 0) => (
            "Bjarki. I was a dentist. Now I'm the hospital. What hurts?",
            vec![("Patch me up.", Heal), ("I'm glowing. (1 RadFlush)", Decontaminate), ("Any advice?", Go(1)), ("Nothing. Goodbye.", Bye)],
        ),
        (Who::Bjarki, _) => (
            "Break down what you find. There's a bench by the wall; a camera's glass and a dead laptop's guts are worth more than either was new. Stay indoors when the clicking starts. And the draugar? They were people. They don't mind the crater. They like it.",
            vec![("Thanks.", Bye)],
        ),
        (Who::Una, 0) => (
            "Sit with me. The ship's pointing the right way, you know. Everyone else in this city looks at the hole. Sólfar looks at the sea.",
            vec![("Aren't you afraid out here?", Go(1)), ("What have you seen?", Go(2)), ("Goodbye.", Bye)],
        ),
        (Who::Una, 1) => ("The foxes come at dusk. Big as ponies, some of them, and bald. They never touch me. I used to feed one, before.", vec![("Right.", Go(0))]),
        (Who::Stella, 0) => (
            "Mind the ropes. If you're from the Tollmen, we've already paid. If you're from the hole, turn round. If you're hungry, sit.",
            vec![("Who are the Tollmen?", Go(1)), ("What's wrong with the people at the hole?", Go(2)), ("Why live on a boat that can't sail?", Go(3)), ("Fair winds.", Bye)],
        ),
        (Who::Stella, 1) => ("Boys with scrap walls. They hold Austurvöllur and Hlemmur and charge you for walking between. Used to be a neighbourhood watch, if you can believe it. The watching stuck. The neighbourhood didn't.", vec![("Another thing.", Go(0))]),
        (Who::Stella, 2) => (
            "The Ember. They say it's warm down there, and it is. They sit by it until they stop minding. The ones who sit longest get big. Haugbúi, my grandmother would have said. Mound-dweller. Don't fight one on foot in the open. Get indoors, they don't fit.",
            vec![("Another thing.", Go(0))],
        ),
        (Who::Stella, _) => ("She sailed right up here on the wave. Twelve metres of water under a boat that wanted four. Everything I own was aboard, so I never saw a reason to get off.", vec![("Another thing.", Go(0))]),
        (Who::Gunnar, 0) => (
            "Careful, that's a rutabaga. That one as well. Everything you're standing near is a rutabaga.",
            vec![("How does anything grow here?", Go(1)), ("Is it safe around the hill?", Go(2)), ("I'll watch my step.", Bye)],
        ),
        (Who::Gunnar, 1) => ("We scraped off the top half-metre and threw it over the wall. Took six of us four summers. Now we grow in what the glaciers left. It tastes of stone, but it doesn't tick.", vec![("Another thing.", Go(0))]),
        (Who::Gunnar, _) => ("Follow the cairns with the orange rags, they mark the way folk have walked without clicking. White paint is ours. Red paint, have cans ready. Green paint, go back.", vec![("Another thing.", Go(0))]),
        (Who::Kari, 0) => (
            "Hands where I can see them. Good. Now wipe your feet, there's a bomb in there and Ragna's just swept round it.",
            vec![("A bomb?", Go(1)), ("Who do you keep out?", Go(2)), ("Feet wiped.", Bye)],
        ),
        (Who::Kari, 1) => ("Everyone says one fell on us. Two fell. This one landed in the football pitch and lay there. My father walked up and knocked on it. It's that sort of town.", vec![("Right.", Go(0))]),
        (Who::Kari, _) => ("Tollmen, mostly. They've forts out past Hlemmur, timber ones. Draugar don't bother us. They come as far as the wall, listen for a bit, and go home.", vec![("Right.", Go(0))]),
        (Who::Ragna, 0) => (
            "Welcome to Skrot. Every sheet of it was something else once. The gate was a Boeing. What are you: buying, selling, or lost?",
            vec![("Why build round a bomb?", Go(1)), ("There are empty camps all over the city.", Go(2)), ("Just looking.", Bye)],
        ),
        (Who::Ragna, 1) => ("Because nobody robs a town with a bomb in it. The Tollmen came once, forty of them. Ottó stood on the casing with a hammer and asked them to leave. They left.", vec![("Another thing.", Go(0))]),
        (Who::Ragna, _) => ("That was us, the first ten years. Four families, a fire, a line of washing. Some got sick. Some were late paying. The clever ones came here and brought their roofs with them.", vec![("Another thing.", Go(0))]),
        (Who::Otto, 0) => ("Shh. Put your hand on it. Go on. Warm, isn't it?", vec![("Is it going to explode?", Go(1)), ("What does NO 2 mean?", Go(2)), ("I'll keep my hands to myself.", Bye)]),
        (Who::Otto, 1) => ("I was an electrician. I've had the panel off. There is no fuse in it. There's no place for a fuse in it. Somebody dropped this on us with great care, and it isn't a bomb.", vec![("Then what is it?", Go(3))]),
        (Who::Otto, 2) => ("That there was a number one. You've seen the hole. I often wonder who was counting, and how far they got.", vec![("Hm.", Go(0))]),
        (Who::Otto, _) => ("It hums. Low, all night. The hole at the airport hums as well. I've stood halfway between with my eyes shut. They're taking turns.", vec![("I should go.", Bye)]),
        (Who::Disa, 0) => (
            "Sit anywhere that holds you. It's soup. It was soup yesterday. If you're bleeding, bleed on the lino, it wipes.",
            vec![("Could you patch me up?", Heal), ("Heard anything lately?", Go(1)), ("Not hungry.", Bye)],
        ),
        (Who::Disa, _) => ("The robots at Harpa have started a new programme. Kári heard it from the shore road. Mahler, he says, and they've left gaps for the audience to cough.", vec![("Good for them.", Bye)]),
        (Who::Una, _) => (
            "Lights, under the water, going round the point. Regular as a ferry. And one night all the draugar in Hlíðar stopped and faced the airport for an hour. Like listening to a sermon.",
            vec![("I'll leave you to it.", Bye)],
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
            log.say("QUEST STARTED: Hot Water");
        }
        Act::HandOver => {
            pl.bag.take(Item::PumpController, 1);
            for (i, n) in [(Item::Rifle, 1), (Item::RifleAmmo, 20), (Item::ArmourPlate, 1), (Item::MedKit, 2)] {
                pl.bag.add(i, n);
                log.say(format!("{} ({n}) added.", i.def().name));
            }
            *q = Quest::Done;
            log.say("QUEST COMPLETED: Hot Water");
            return Mode::Talk(who, 0);
        }
        Act::Heal => {
            pl.hp = pl.max_hp();
            log.say("Your wounds are dressed.");
        }
        Act::Decontaminate => {
            if pl.bag.take(Item::RadFlush, 1) {
                pl.rads = 0.0;
                log.say("Radiation cleared.");
            } else {
                log.say("You have no RadFlush.");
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
