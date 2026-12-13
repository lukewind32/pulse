// Daily quotes. Entries are "text|author". Lines with no author are original to this app.
const QUOTES = `
A journey of a thousand miles begins with a single step.|Lao Tzu
It is not because things are difficult that we do not dare; it is because we do not dare that they are difficult.|Seneca
While we are postponing, life speeds by.|Seneca
If you do not know to which port you are sailing, no wind is favorable.|Seneca
Waste no more time arguing what a good person should be. Be one.|Marcus Aurelius
What stands in the way becomes the way.|Marcus Aurelius
Very little is needed to make a happy life.|Marcus Aurelius
First say to yourself what you would be; then do what you have to do.|Epictetus
No great thing is created suddenly.|Epictetus
Nothing great was ever achieved without enthusiasm.|Ralph Waldo Emerson
Trust thyself: every heart vibrates to that iron string.|Ralph Waldo Emerson
Write it on your heart that every day is the best day in the year.|Ralph Waldo Emerson
Hitch your wagon to a star.|Ralph Waldo Emerson
Only that day dawns to which we are awake.|Henry David Thoreau
If you have built castles in the air, your work need not be lost. Now put the foundations under them.|Henry David Thoreau
Well done is better than well said.|Benjamin Franklin
Little strokes fell great oaks.|Benjamin Franklin
Diligence is the mother of good luck.|Benjamin Franklin
Far and away the best prize that life offers is the chance to work hard at work worth doing.|Theodore Roosevelt
It is hard to fail, but it is worse never to have tried to succeed.|Theodore Roosevelt
Optimism is the faith that leads to achievement.|Helen Keller
Our doubts are traitors, and make us lose the good we oft might win, by fearing to attempt.|William Shakespeare
How far that little candle throws his beams! So shines a good deed in a weary world.|William Shakespeare
Hope is the thing with feathers that perches in the soul.|Emily Dickinson
I dwell in Possibility.|Emily Dickinson
If there is no struggle, there is no progress.|Frederick Douglass
I am not afraid of storms, for I am learning how to sail my ship.|Louisa May Alcott
Success is to be measured not so much by the position reached as by the obstacles overcome.|Booker T. Washington
Fortune favors the bold.|Virgil
Whoever has begun has half done.|Horace
Chance favors only the prepared mind.|Louis Pasteur
Great works are performed not by strength but by perseverance.|Samuel Johnson
To strive, to seek, to find, and not to yield.|Alfred, Lord Tennyson
A man's reach should exceed his grasp, or what's a heaven for?|Robert Browning
How wonderful it is that nobody need wait a single moment before starting to improve the world.|Anne Frank
No act of kindness, no matter how small, is ever wasted.|Aesop
Slow and steady wins the race.|Aesop
No one knows what they can do until they try.|Publilius Syrus
While there is life, there is hope.|Cicero
Dripping water hollows out stone.|Ovid
Fall seven times, stand up eight.|Japanese proverb
Even monkeys fall from trees.|Japanese proverb
Piled-up dust can become a mountain.|Japanese proverb
Three years sitting on a stone will warm it.|Japanese proverb
The best time to plant a tree was twenty years ago. The second best time is now.|Proverb
Be not afraid of growing slowly; be afraid only of standing still.|Chinese proverb
A gem is not polished without rubbing.|Chinese proverb
Talk does not cook rice.|Chinese proverb
Little by little, the bird builds its nest.|French proverb
Step by step one goes far.|Dutch proverb
A smooth sea never made a skilled sailor.|English proverb
Where there is a will, there is a way.|English proverb
Many hands make light work.|English proverb
Well begun is half done.|Proverb
The night is darkest just before the dawn.|Proverb
Little by little fills the pot.|Tanzanian proverb
If you want to go fast, go alone. If you want to go far, go together.|Proverb
After rain comes fair weather.|Proverb
He who asks a question does not lose his way.|Proverb
Who does not risk, does not drink champagne.|Russian proverb
The work praises the craftsman.|German proverb
Drop by drop, a lake is formed.|Proverb
Begin before you feel ready.
Small steps still move you forward.
Today is a good day to start the thing you keep postponing.
Progress likes a quiet morning and a clear first task.
You do not have to see the whole road to take the next turn.
Do the hard thing while the coffee is still warm.
One finished page beats ten imagined chapters.
Let your effort be steady and your expectations kind.
The first draft only has to exist.
Courage is often just showing up again.
Make room for the work that matters most.
A calm mind finds doors a hurried one walks past.
Your pace is allowed to be your own.
Practice turns the impossible into the familiar.
Ask the question; the room is probably wondering too.
Rest is part of the climb.
Done with care is better than done in a panic.
Choose one thing and give it your whole attention.
A better day can begin at any hour.
Curiosity is a good compass when the map runs out.
Be the person who finishes kindly.
What you repeat, you become good at.
Start where the light is and work outward.
Mistakes are tuition; collect the lesson.
There is strength in saying not yet instead of never.
Tidy one corner and the whole room breathes easier.
Your future self is grateful for tonight's small effort.
Keep the promise you made to yourself this morning.
Listen twice before deciding once.
The mountain does not need to shrink for you to grow.
Good things often arrive disguised as ordinary work.
Give yourself credit for the distance already covered.
A question asked today saves a detour tomorrow.
Patience is momentum you cannot see yet.
Leave people a little lighter than you found them.
Energy follows action more often than action follows energy.
You can be a beginner and still be brave.
Simplify, then take the step.
The best apology is changed behaviour.
Hard days count toward the total too.
Make something that did not exist this morning.
When in doubt, be generous.
A short walk can untangle a long problem.
Nobody else has your exact view; share it.
Consistency is a quiet form of talent.
Let go of the version of the day you planned and meet the one you have.
Finish something small and let it carry you to something larger.
Your attention is precious; spend it on purpose.
Kind words cost little and travel far.
The obstacle may be showing you where to dig.
Try it badly first, then try it better.
You are allowed to change your mind when you learn more.
Every expert has a folder of early attempts.
Give the problem one more honest hour.
Celebrate the quiet wins.
What feels slow may simply be deep.
Do one thing today that your future will thank you for.
Confidence grows after the attempt, not before it.
Clear the smallest hurdle first and build from there.
A good plan leaves space for surprise.
Be stubborn about the goal and flexible about the route.
The work in front of you is enough for now.
Notice what went right.
Strong roots are grown out of sight.
Say thank you while the moment is still fresh.
An honest no protects a wholehearted yes.
You do not need permission to improve.
Let effort be your answer to doubt.
Each sunrise is an unused page.
The next attempt knows more than the last one did.
Slow down enough to do it well.
Help someone and watch your own load lighten.
Discipline is remembering what you wanted.
Turn worry into one concrete action.
You have survived every difficult day so far.
Leave a margin for wonder.
Improvement hides in the details you are willing to revisit.
Show up, even if only for ten minutes.
The door you are nervous about may open easily.
Keep your standards high and your voice gentle.
A tired idea may only need a night's sleep.
Plant now; argue with the weather later.
Your example teaches louder than your advice.
Trade one excuse for one experiment.
Gratitude turns what you have into plenty.
Some knots loosen only when you stop pulling.
Build the habit, and the habit will build you.
Write it down and it becomes easier to carry.
There is no small part in a good effort.
Choose progress over the comfort of waiting.
Let today be practice, not a verdict.
The brave thing and the kind thing are often the same.
Look up; the sky has no deadline.
A steady hand is earned one repetition at a time.
You can restart without starting over.
Offer your best and release the rest.
Big dreams eat breakfast and do their chores.
Understanding often begins with admitting you are lost.
Protect the hour when you think most clearly.
Do not let a perfect plan delay a good start.
What you water will grow.
Meet the day with open hands.
The hardest part is usually the threshold.
A little courage in the morning changes the whole afternoon.
Learn the name, hold the door, keep the word.
Quiet work can make a loud difference.
Your effort today is a letter to tomorrow.
Stay long enough to get past the awkward part.
Enjoy the climb; the summit is brief.
The smallest light matters most in the darkest room.
Be patient with people who are still learning, including you.
If it matters, give it a place on the calendar.
Momentum is built from kept appointments with yourself.
A wrong turn still shows you the country.
Speak to yourself as you would to a friend.
Fix what you can, forgive what you cannot.
Today, finish before you polish.
The answer is often one honest conversation away.
Hold your goals firmly and your pride loosely.
Good questions are a form of care.
Let the past advise you, not command you.
An ordinary day done well is an achievement.
Breathe first, then reply.
Give your ideas a chance to be heard by you.
You are closer than you were yesterday.
The effort nobody sees is the foundation everyone stands on.
Make it easy to do the right thing twice.
Hope works best with its sleeves rolled up.
Wonder is a renewable resource.
Do not measure your beginning against someone else's middle.
A promise kept is a bridge built.
Choose the task that makes the others easier.
There is dignity in trying again.
Calm is something you can practise.
Leave the trail better marked than you found it.
The page will not fill itself, but one sentence will get you going.
Bring your full self to the small moments.
Difficulty is often the sound of learning.
Cheer loudly for other people; there is room for everyone.
A clear finish line makes the running easier.
Invest in the things that compound: health, skill, friendship.
Your mood is weather; your values are climate.
When the load is heavy, carry it in pieces.
Make today's version a little truer than yesterday's.
Be interested more than interesting.
The first yes to yourself is the one that counts.
Keep a little faith in what you cannot yet prove.
Sharpen the tool, then swing.
Sometimes the win is simply not giving up.
Let your kindness be specific.
A closed door can end a long hallway of guessing.
What you practise in calm, you can find in a storm.
Great teams begin with one person being dependable.
Wake up to what is possible before what is pressing.
If you cannot do all of it, do the part that is yours.
The view improves for those who keep walking.
Honest work ages well.
Allow yourself to be surprised by what you can do.
Ten minutes of focus can rescue a whole day.
Forgive the morning and reclaim the afternoon.
Carry questions lightly and commitments seriously.
The river gets where it is going by going around.
Effort is the one vote you always get to cast.
Keep building; clarity arrives with the walls.
A gentle start is still a start.
Say what you mean and mean it kindly.
Let your actions introduce you.
You can do a difficult thing without doing it dramatically.
Look for the lesson before looking for the blame.
The future is assembled from todays.
Curiosity makes even chores into discoveries.
Stand tall; you have earned your place to learn.
Better a short step than a long hesitation.
Some of your best work has not been imagined yet.
The garden forgives a missed day; just come back.
Make decisions you would be glad to explain.
Joy is worth scheduling.
When you cannot find motivation, borrow routine.
Clarity comes from doing, not only from thinking.
Lift as you climb.
There is always one next useful thing.
Trust the slow accumulation of good choices.
Attention is how love gets things done.
Do not wait to be fearless; bring the fear along.
An open mind travels light.
Keep your eyes on the step and your heart on the horizon.
A problem shared is a problem with more handles.
The day does not have to be perfect to be good.
Improve one percent and be pleased about it.
Your limits are worth testing gently.
Put your phone down and pick your head up.
Create more than you criticise.
The quiet yes to practice is louder than talent.
Every finished thing was once a shaky idea.
Choose the response you will be proud of later.
Tend to your friendships before they need repair.
A humble beginning leaves plenty of room to rise.
Spend less time rehearsing failure.
Let good enough carry you until great arrives.
Small acts of order make space for big acts of imagination.
You are the author of the next sentence.
What you do with a spare minute adds up.
Be early to forgive and slow to assume.
Strength can sound like asking for help.
Aim high, then look after your footing.
The point of rest is to return to yourself.
Make the call you have been avoiding.
Persistence is simply hope with a schedule.
Admire the stars, then mind the next step.
Carry yourself like someone worth keeping promises to.
The simplest honest path is often the shortest.
Every season has something to teach.
You cannot control the tide, but you can tend your boat.
Say yes to learning something that makes you feel new.
Good habits are gifts that keep arriving.
Act on the idea while it is still warm.
A day with one brave moment is not wasted.
Give more than the minimum to the things you love.
Stillness is not the same as being stuck.
Let your work be a way of saying you care.
The next chapter does not need the last one's permission.
Find the part you can enjoy and begin there.
A clean slate is available every morning.
Do what is right before what is easy to defend.
Perseverance looks ordinary up close.
Keep showing up for the person you are becoming.
There is time for what you decide is important.
Laugh when you can; it lightens the pack.
The strongest voice in the room can also be the calmest.
Make peace with being a work in progress.
Try the door before deciding it is locked.
Your care is visible in what you finish.
Trade comparison for curiosity.
A wise pause can prevent a long repair.
Let today's effort be its own reward.
Keep going; the middle is where stories get good.
Choose depth over hurry.
The thing you are good at was once new to you.
One thoughtful message can change someone's week.
Set the bar where you must stretch, not snap.
Give the dream a deadline and a first step.
When the path forks, follow what you can respect.
Order your day, but leave a window open.
The sun does not rush, and it still arrives.
You will not regret having tried sincerely.
Grow at the speed of real understanding.
Put the big rock in first.
Be someone's good news today.
Where you place your patience, something can bloom.
Knowing your reason makes the effort lighter.
Count what you gave, not only what you got.
The climb teaches what the map cannot.
A focused hour is a small fortune.
Keep an honest score and a generous heart.
Not every victory needs an audience.
Readiness is often built on the way.
The best view of a worry is from the far side of action.
Let your curiosity outlast your frustration.
Good character is assembled in unremarkable moments.
Shine without needing to outshine.
Step outside; perspective lives there.
You can hold both ambition and contentment.
Make the next hour count, not the next decade.
Finish the day with something you would happily begin again.
An encouraging word is never out of season.
The effort to understand someone is rarely wasted.
Stay teachable and you stay young.
Honour your energy and use it well.
A thousand small repairs make a life sturdy.
The first step is allowed to wobble.
Be the calm you were looking for.
Let what you learned yesterday make today easier.
Care for the craft and the results will follow more often.
Hard ground still takes seed with enough patience.
Keep something to look forward to.
Your next idea may be hiding behind a good night's sleep.
Lead with listening.
Give yourself the grace to be unfinished.
Today holds at least one thing worth remembering.
Open the window, then open the notebook.
Let today's first choice be a good one.
Sometimes progress is just one fewer thing to fear.
Put your energy where it can leave a mark.
The bridge is crossed one plank at a time.
Offer help before it has to be requested.
Protect your enthusiasm; it is useful fuel.
A thoughtful pause is still part of the work.
Learn something today only because it delights you.
Keep your word small enough to keep and big enough to matter.
The quickest way through a task is often to begin it.
Be gentle with the person you were; they got you here.
A good teammate makes the hard parts less lonely.
Let the evening find you satisfied, not merely busy.
Take the compliment and keep growing.
Somewhere in today is a chance to be generous.
Cut the task in half, then in half again, and start.
Notice the person who is usually overlooked.
Where you are is a fine place to begin.
Hold on to the questions that make you lean forward.
Done today is kinder than dreaded tomorrow.
Let your calendar reflect what your heart claims.
A new skill is waiting on the far side of feeling clumsy.
Speak up for the good idea, even the shy one.
Order follows one decision made and kept.
You can be proud and still be hungry to improve.
The road feels shorter with someone to walk it beside.
Measure twice, encourage often.
Let a setback be a comma rather than a full stop.
Show the draft; feedback is a gift in plain wrapping.
The morning does not ask about yesterday.
Spend a moment admiring something that grew slowly.
Your best effort changes from day to day; offer today's.
Stand by your values when it is inconvenient.
Leave one thing better than you needed to.
The first mile is mostly a conversation with doubt.
Skill is patience that has been paying attention.
Unclench your jaw and begin again.
Being reliable is a quiet superpower.
Seek the fact before forming the fear.
Turn off the noise and hear your own good sense.
There is pride in work done the long way when it must be.
A shared laugh can restart a stalled day.
Give a new idea until lunch before judging it.
When you finish, look back long enough to smile.
The next right thing rarely needs an announcement.
Let ambition walk with good manners.
Practise noticing enough.
Keep a light on for your own potential.
The harder conversation may be the shorter road.
Make your future mornings easier tonight.
An honest attempt teaches more than a clever excuse.
Be faithful to the small thing and see where it leads.
Every map was drawn by someone willing to walk.
Ease is often earned by earlier effort.
Trust yourself with one more step.
The goal is not to hurry but to arrive well.
Turn the page; do not tear out the chapter.
Some days you lead, some days you simply hold the line.
Your presence can be the help someone needs.
Choose the friend who tells you the truth, and be one.
The idea you keep returning to deserves a test.
Let patience do the part force cannot.
Keep your sense of play; serious work needs it.
A thing made with affection tends to show it.
If today is heavy, lower the load, not your worth.
End the day by naming one good moment.
Tomorrow is shaped by the way you close today.
Walk toward the thing that both scares and interests you.
Respect the basics; they carry everything else.
A little preparation turns nerves into readiness.
Let generosity be your habit, not your exception.
Stay curious about people you think you already know.
The work gets lighter when you stop arguing with it.
Give yourself a finish line you can see from here.
What you learn by doing tends to stay.
Good news can start with your next sentence.
Keep the faith and keep the receipts of your progress.
Look for the helper's job in every problem.
There is more courage in you than the quiet days reveal.
Let your standards rise as your skill does.
The smallest kindness can outlast the largest speech.
Do not hurry past the moment you once hoped for.
Begin gently, continue faithfully.
Your story has room for a better afternoon.
Ask what would make this easier, then do that.
One brave email can move a stubborn week.
The steady lamp is more useful than the brief firework.
Give today a purpose you can say in one line.
`.trim().split('\n').map(line => line.split('|'));

// A fixed shuffle stepped one place per day: every quote appears once before any returns,
// so with more than 366 entries none can come up twice within a year.
const QUOTE_ORDER = (() => {
  const order = QUOTES.map((_, i) => i);
  let seed = 20261212;
  const random = () => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296;
  for (let i = order.length - 1; i > 0; i--) {
    const j = Math.floor(random() * (i + 1));
    [order[i], order[j]] = [order[j], order[i]];
  }
  return order;
})();

function quoteFor(date) {
  const day = Math.round(Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / 86400000);
  return QUOTES[QUOTE_ORDER[day % QUOTE_ORDER.length]];
}
