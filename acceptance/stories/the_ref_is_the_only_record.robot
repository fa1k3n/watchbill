*** Settings ***
Documentation     Story #846, the plan's ref is the only record: wb reads no tracker and no change, and everything that comes from outside enters it as text.
...               The tracker is a stand-in that writes down each call, so a test sees that wb never asked it.
Library           ../WbLibrary.py
Test Tags         story-846
Test Setup        A Repository Whose Tracker Is Watched
Test Teardown     Close The Folder


*** Variables ***
${JOB}            The brake controller holds its torque when the pedal is released.
${MUST}           1. must The pedal is read once, in src/pedal.c.
${NOTE}           2. note The torque is written in two units.
${SOURCE}         https://tracker.example.org/77#comment-5
@{QUESTIONS}      Which brake does the plan mean?    the tests check one brake or the other    The rear brake.    Which word names the torque the controller holds?
@{FILLED IN}      q1: 1    q2: 1


*** Test Cases ***
A job taken in from a file is planned and given to the roles, and no tracker is asked
    [Documentation]    Holds already: since #605 a role is given the text the plan holds, and no issue_text is run for it. The tester stands for the roles after the planner.
    [Tags]    WB-STORY-136
    Take The Job In    brakes    ${JOB}    file
    Exit Status Should Be    0
    ${plan}=    The Plan Named    brakes
    The Next Role Of The Plan Should Be    ${plan}    planner
    The Plan Has A Branch Of Work    brakes
    The Planner Wrote The File Of The Plan With No Questions    ${plan}
    The Plan Is Accepted    ${plan}
    The Session Of The Role Shows What It Is Given    tester    ${plan}
    The Session Should Have Been Given    ${JOB}
    The Tracker Should Never Have Been Read

A job taken in from standard input is planned, and no tracker is asked
    [Documentation]    Ongoing: wb plan refuses -F -, as it reads no standard input.
    [Tags]    ongoing    WB-STORY-136
    Take The Job In    brakes    ${JOB}    standard input
    Exit Status Should Be    0
    ${plan}=    The Plan Named    brakes
    The Only Plan Should Hold The Job Of The Text And No Plan Yml    ${JOB}
    The Next Role Of The Plan Should Be    ${plan}    planner
    The Session Of The Role Shows What It Is Given    planner    ${plan}
    The Session Should Have Been Given    ${JOB}
    The Tracker Should Never Have Been Read

A job whose text came from an issue is never compared with the issue again
    [Documentation]    Ongoing: wb status <plan> still runs issue_text for a job whose source is that pattern, and says "job changed" (#240).
    [Tags]    ongoing    WB-STORY-136
    ${source}=    The Source Of The Issue    brakes
    Take The Job In    brakes    ${JOB}    file    ${source}
    Exit Status Should Be    0
    ${plan}=    The Plan Named    brakes
    The Next Role Of The Plan Should Be    ${plan}    planner
    Run Wb    status    ${plan}
    Exit Status Should Be    0
    Standard Output Should Contain    brakes
    Standard Output Should Not Contain    job changed
    Standard Error Should Not Contain    job changed
    The Tracker Should Never Have Been Read

No command takes a job in from the tracker
    [Documentation]    Ongoing: wb plan --from still runs issue_text and takes in what it prints (#520).
    [Tags]    ongoing    WB-STORY-136
    Take The Job In From The Tracker    brakes    7
    Exit Status Should Not Be    0
    No Ref Should Be Under    refs/watchbill/plans/
    The Tracker Should Never Have Been Read

The reviewer is given the job as the plan holds it, and nothing of the change's text
    [Documentation]    Ongoing: wb start reviewer still runs change_text and change_comment_bodies, and gives the session what they print (WB-PUSH-22).
    [Tags]    ongoing    WB-STORY-136    WB-STORY-137
    ${plan}=    The Plan Brakes Is Built
    The Session Of The Role Shows What It Is Given    reviewer    ${plan}    14
    The Session Should Have Been Given    The brakes of the test bench are checked.
    The Session Should Not Have Been Given    The description of the change.
    The Tracker Should Never Have Been Read

A review's findings stay as the ref holds them, whatever becomes of the comments on the change
    [Documentation]    Ongoing: the reviewer's findings are a comment on the change alone, and wb status and the fixer read them there (WB-STATUS-351, WB-PUSH-22).
    [Tags]    ongoing    WB-STORY-137
    ${plan}=    The Plan Brakes Is Built
    The Reviewer Ends Its Round On The Plan With    ${plan}    14    ${MUST}    ${NOTE}
    The Change Holds The Review Of The Plan    ${plan}    ${MUST}    ${NOTE}
    ${posted}=    The Status Of The Plan    ${plan}
    The Review Of The Plan Should Have Findings Open    ${plan}    1
    The Next Role Of The Plan Should Be    ${plan}    fixer
    The Change Holds The Review Of The Plan    ${plan}    1. note All reads well.
    ${edited}=    The Status Of The Plan    ${plan}
    The Status Should Be The Same    ${posted}    ${edited}
    The Change Holds No Comment
    ${removed}=    The Status Of The Plan    ${plan}
    The Status Should Be The Same    ${posted}    ${removed}
    The Tracker Should Never Have Been Read

The fixer is given the findings of the ref, whatever the comments on the change say
    [Documentation]    Ongoing: wb start fixer takes the findings from the comments on the change (change_comment_bodies).
    [Tags]    ongoing    WB-STORY-137
    ${plan}=    The Plan Brakes Is Built
    The Reviewer Ends Its Round On The Plan With    ${plan}    14    ${MUST}    ${NOTE}
    The Change Holds The Review Of The Plan    ${plan}    1. must Paint the pedal red.
    The Session Of The Role Shows What It Is Given    fixer    ${plan}    14
    The Session Should Have Been Given    ${MUST}
    The Session Should Have Been Given    ${NOTE}
    The Session Should Not Have Been Given    Paint the pedal red.
    The Tracker Should Never Have Been Read

A finding a person brings in as text counts as a finding, signed by the person
    [Documentation]    Ongoing: no command records a person's finding. The child that cuts the read of the findings names the command.
    [Tags]    ongoing    WB-STORY-137
    ${plan}=    The Plan Brakes Is Built
    The Reviewer Ends Its Round On The Plan With    ${plan}    14    No findings.
    The Change Holds The Review Of The Plan    ${plan}    No findings.
    The Ref Of The Plan Is Kept As It Is    ${plan}
    Bring The Findings Of A Person In    ${plan}    ${MUST}    ${NOTE}
    Exit Status Should Be    0
    ${record}=    The Record Of The Answers    ${plan}
    The Record Should Hold    ${record}    ${MUST}    ${NOTE}
    The Review Of The Plan Should Have Findings Open    ${plan}    1
    The Next Role Of The Plan Should Be    ${plan}    fixer
    The Tracker Should Never Have Been Read

A review of a change with no plan asks the tracker nothing
    [Documentation]    Ongoing: for a change with no plan, wb start reviewer still reads the stamps, the text and the comments of the change. The owner dropped these reads on 2026-12-15 (#846, question 1).
    [Tags]    ongoing    WB-STORY-137
    The Plan Has A Branch Of Work    doors
    Start The Reviewer Of A Change With No Plan    15    plan-doors
    Wb Should Say    wb start reviewer:    change 15
    The Tracker Should Never Have Been Read

Answers from a file, from standard input and in words are written as the same record
    [Documentation]    Ongoing: wb answer takes no -F and no -m.
    [Tags]    ongoing    WB-STORY-138
    ${plan}=    The Plan Brakes Has Two Questions Open
    Answer The Plan By    file    ${plan}    q1: 1    q2: 2
    Exit Status Should Be    0
    ${file}=    The Record Of The Answers    ${plan}
    The Record Should Hold    ${file}    [answers] ${plan} q1>planner q2>planner    q1: 1    q2: 2
    Every Question Of The Plan Should Be Answered    ${plan}    q1    q2
    FOR    ${way}    IN    standard input    words    file and words
        The Ref Of The Plan Is Put Back    ${plan}
        Every Question Of The Plan Should Be Open    ${plan}    q1    q2
        Answer The Plan By    ${way}    ${plan}    q1: 1    q2: 2
        Exit Status Should Be    0
        ${record}=    The Record Of The Answers    ${plan}
        The Records Should Be The Same    ${file}    ${record}
        Every Question Of The Plan Should Be Answered    ${plan}    q1    q2
    END

A question answered twice in the whole text is refused, and nothing is recorded
    [Documentation]    Ongoing: wb answer takes no -F and no -m, so it adds up no text. The word twice in the refusal is proposed.
    [Tags]    ongoing    WB-STORY-138
    ${plan}=    The Plan Brakes Has Two Questions Open
    Answer The Plan By    file and words    ${plan}    q1: 1    q2: 1    q1: 2
    The Answers Should Be Refused In One Line Saying    q1    twice
    The Ref Of The Plan Should Be As It Was    ${plan}
    Every Question Of The Plan Should Be Open    ${plan}    q1    q2

A text that does not read is refused whole, naming the line and what was expected
    [Documentation]    Ongoing: wb answer takes no -F, so it reads no text.
    [Tags]    ongoing    WB-STORY-138
    ${plan}=    The Plan Brakes Has Two Questions Open
    Answer The Plan By    file    ${plan}    q1: 1    the second word is fine
    The Text Should Be Refused Whole Naming The Line    2
    The Ref Of The Plan Should Be As It Was    ${plan}
    Every Question Of The Plan Should Be Open    ${plan}    q1    q2

A question left on the tracker counts for nothing, for a plan that has a ref
    [Documentation]    Holds already: since #659 no question is read from the tracker, and for a plan with a ref no issue_comments is run. The plan here has its ref and no branch yet.
    [Tags]    WB-STORY-138
    A Plan Of One Job    brakes
    ${plan}=    The Plan Named    brakes
    The Issue Of The Plan Holds A Question    ${plan}
    The Next Role Of The Plan Should Be    ${plan}    planner
    Every Question Of The Plan Should Be Open    ${plan}
    The Tracker Should Never Have Been Read

A plan from before the ref, known by its branch alone, is not looked for on the tracker
    [Documentation]    Ongoing: wb status still runs issue_comments, change_of_branch and issue_address for a plan with no ref, as one begun before 0.12.0 (WB-ANSWER-52). The owner dropped these reads on 2026-12-15 (#846, question 1).
    [Tags]    ongoing    WB-STORY-138    WB-STORY-140
    The Plan Has A Branch Of Work    7
    The Issue Of The Plan Holds A Question    7
    The Status Of The Plan    7
    Exit Status Should Be    0
    Standard Output Should Contain    plan-7
    Every Question Of The Plan Should Be Open    7
    The Tracker Should Never Have Been Read

With notices that fail, the plan goes on as it would
    [Documentation]    Ongoing: where change_comment fails the findings are nowhere, as the ref does not hold them.
    [Tags]    ongoing    WB-STORY-139
    ${plan}=    The Plan Brakes Is Built
    The Tracker Takes No Notice
    The Reviewer Ends Its Round On The Plan With    ${plan}    14    ${MUST}
    The Review Should Stand On The Ref Alone    ${plan}

With no pattern for a notice, the plan goes on as it would
    [Documentation]    Ongoing: where watchbill.yml has no change_comment the findings are nowhere, as the ref does not hold them.
    [Tags]    ongoing    WB-STORY-139
    The Team Has No Pattern For A Notice
    ${plan}=    The Plan Brakes Is Built
    The Reviewer Ends Its Round On The Plan With    ${plan}    14    ${MUST}
    The Review Should Stand On The Ref Alone    ${plan}

The status of a plan is the same on a machine that reaches the tracker and on one that does not
    [Documentation]    Ongoing: wb status still runs change_of_branch and change_comment_bodies, and does not read the plan where they fail.
    [Tags]    ongoing    WB-STORY-140
    ${plan}=    The Plan Brakes Is Built
    The Reviewer Ends Its Round On The Plan With    ${plan}    14    ${MUST}
    The Change Holds The Review Of The Plan    ${plan}    ${MUST}
    ${reached}=    The Status Of The Plan    ${plan}
    The Tracker Is Cut Off
    ${cut off}=    The Status Of The Plan    ${plan}
    The Status Should Be The Same    ${reached}    ${cut off}
    The Review Of The Plan Should Have Findings Open    ${plan}    1
    The Next Role Of The Plan Should Be    ${plan}    fixer
    The Tracker Should Never Have Been Read

With no change given, the status names the branch to merge
    [Documentation]    Ongoing: wb status asks the tracker for the change of the branch (change_of_branch) and names that one. The owner, 2026-12-16 (#846, question 2; #858).
    [Tags]    ongoing    WB-STORY-140
    ${plan}=    The Plan Brakes Is Built
    The Reviewer Ends Its Round On The Plan With    ${plan}    14    No findings.
    The Change Holds The Review Of The Plan    ${plan}    No findings.
    The Next Step Of The Plan Should Be To Merge    ${plan}    plan-brakes
    The Tracker Should Never Have Been Read

A change whose number is given as text is the one the status names to merge
    [Documentation]    Ongoing: no command records the number of a change on the plan's ref. The tracker of this test names another number, which counts for nothing (#846, question 2; #858).
    [Tags]    ongoing    WB-STORY-140
    ${plan}=    The Plan Brakes Is Built
    The Reviewer Ends Its Round On The Plan With    ${plan}    14    No findings.
    The Change Holds The Review Of The Plan    ${plan}    No findings.
    The Tracker Has The Change Of The Branch    9    plan-brakes
    Tell Wb The Change Of The Plan    ${plan}    14
    Exit Status Should Be    0
    The Next Step Of The Plan Should Be To Merge    ${plan}    \#14
    The Tracker Should Never Have Been Read

An answer a relay brings in counts as the person's, and names the relay and its source
    [Documentation]    Ongoing: .watchbill/signers knows no role relay, and wb answer takes no person an answer is for.
    [Tags]    ongoing    WB-STORY-141
    ${plan}=    The Plan Brakes Has Two Questions Open
    A Stand In Of The Person Has A Key With The Role    first-mate@example.org    relay
    The Stand In Brings In The Answer Of    ada@example.org    ${SOURCE}    ${plan}    q1: 1    q2: 2
    Exit Status Should Be    0
    ${record}=    The Record Of The Answers    ${plan}
    The Record Should Hold    ${record}    q1: 1    q2: 2
    The Record Should Name    ${record}    ada@example.org    first-mate@example.org    ${SOURCE}
    Every Question Of The Plan Should Be Answered    ${plan}    q1    q2
    The Status Of The Plan Should Say The Answer Is Of    ${plan}    ada@example.org    first-mate@example.org

With no relay named by the team, an answer brought in for a person is refused
    [Documentation]    Ongoing: wb answer takes no person an answer is for, so it does not say that the key is no relay. The key here may answer, for itself alone.
    [Tags]    ongoing    WB-STORY-141
    ${plan}=    The Plan Brakes Has Two Questions Open
    A Stand In Of The Person Has A Key With The Role    first-mate@example.org    answer
    The Stand In Brings In The Answer Of    ada@example.org    ${SOURCE}    ${plan}    q1: 1    q2: 2
    The Answers Should Be Refused In One Line Saying    first-mate@example.org    relay
    The Ref Of The Plan Should Be As It Was    ${plan}
    Every Question Of The Plan Should Be Open    ${plan}    q1    q2

A relay accepts no plan
    [Documentation]    Ongoing: a role wb does not know makes the whole of .watchbill/signers count for nothing, so the refusal is not of the relay's key. An acceptance stays a person's own signed act (#846).
    [Tags]    ongoing    WB-STORY-141
    A Plan Of One Job    brakes
    ${plan}=    The Plan Named    brakes
    The Planner Wrote The File Of The Plan With No Questions    ${plan}
    A Stand In Of The Person Has A Key With The Role    first-mate@example.org    relay
    The Stand In Accepts The Plan    ${plan}
    Exit Status Should Be    1
    The Refusal Of Should Say    accept    first-mate@example.org
    The Refusal Of Should Say    accept    without the role accept
    No Ref Should Be Under    refs/tags/watchbill/accept/

wb answer opens the person's editor with every question and its suggested answer, and takes what is saved
    [Documentation]    Ongoing: wb answer with no words asks one question after another in the terminal.
    [Tags]    ongoing    WB-STORY-142    WB-STORY-138
    ${plan}=    The Plan Brakes Has Two Questions Open
    The Editor Of The Person    takes the second choice of q2
    Answer The Plan In The Editor    ${plan}
    The Editor Should Have Been Opened With    ${QUESTIONS}    ${FILLED IN}
    Exit Status Should Be    0
    Wb Should Have Asked Nothing In The Terminal
    ${edited}=    The Record Of The Answers    ${plan}
    The Record Should Hold    ${edited}    q1: 1    q2: 2
    Every Question Of The Plan Should Be Answered    ${plan}    q1    q2
    The Ref Of The Plan Is Put Back    ${plan}
    Answer The Plan By    file    ${plan}    q1: 1    q2: 2
    Exit Status Should Be    0
    ${file}=    The Record Of The Answers    ${plan}
    The Records Should Be The Same    ${edited}    ${file}

The editor's file saved unchanged takes every suggested answer
    [Documentation]    Ongoing: wb answer opens no editor. wb answer --suggested takes them already.
    [Tags]    ongoing    WB-STORY-142
    ${plan}=    The Plan Brakes Has Two Questions Open
    Take Every Suggested Answer    ${plan}
    Exit Status Should Be    0
    ${taken}=    The Record Of The Answers    ${plan}
    The Record Should Hold    ${taken}    q1: 1    q2: 1
    The Ref Of The Plan Is Put Back    ${plan}
    The Editor Of The Person    leaves the text as it is
    Answer The Plan In The Editor    ${plan}
    The Editor Should Have Been Opened With    ${QUESTIONS}    ${FILLED IN}
    Exit Status Should Be    0
    ${saved}=    The Record Of The Answers    ${plan}
    The Records Should Be The Same    ${taken}    ${saved}

An answer given as a pair of words is refused, and nothing is recorded
    [Documentation]    Ongoing: wb answer still takes a question and its answer as two words of the command, beside the one reader of -m, -F and the editor.
    [Tags]    ongoing    WB-STORY-142
    ${plan}=    The Plan Brakes Has Two Questions Open
    Answer The Plan With A Pair    ${plan}    q1    1
    Exit Status Should Be    2
    The Ref Of The Plan Should Be As It Was    ${plan}
    Every Question Of The Plan Should Be Open    ${plan}    q1    q2

An empty file in the editor answers nothing
    [Documentation]    Ongoing: wb answer opens no editor.
    [Tags]    ongoing    WB-STORY-142
    ${plan}=    The Plan Brakes Has Two Questions Open
    The Editor Of The Person    empties the text
    Answer The Plan In The Editor    ${plan}
    The Editor Should Have Been Opened With    ${QUESTIONS}    ${FILLED IN}
    Exit Status Should Not Be    0
    The Ref Of The Plan Should Be As It Was    ${plan}
    Every Question Of The Plan Should Be Open    ${plan}    q1    q2


*** Keywords ***
A Repository Whose Tracker Is Watched
    The Organisation Has A Runner Whose Session Ends With    0
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign And Answer Is Named
    The Team Has A Tracker Whose Every Call Is Written Down
    Every Untracked File Is Committed

The Plan Brakes Is Built
    [Documentation]    A plan of one job, accepted and built, its branch plan-brakes, whose open change at the tracker is 14.
    A Plan Of One Job    brakes
    The Plan Has A Branch Of Work    brakes
    The Tracker Has The Change Of The Branch    14    plan-brakes
    ${plan}=    The Plan Named    brakes
    The Planner Wrote The File Of The Plan With No Questions    ${plan}
    The Plan Is Accepted    ${plan}
    The Plan Has Been Built    ${plan}    plan-brakes
    RETURN    ${plan}

The Plan Brakes Has Two Questions Open
    A Plan Of One Job    brakes
    The Plan Has A Branch Of Work    brakes
    ${plan}=    The Plan Named    brakes
    The Planner Asked Two Questions In The File Of The Plan    ${plan}
    The Ref Of The Plan Is Kept As It Is    ${plan}
    Every Question Of The Plan Should Be Open    ${plan}    q1    q2
    RETURN    ${plan}

The Review Should Stand On The Ref Alone
    [Documentation]    The change holds no comment of the review: the findings and the next role come from the plan's ref.
    [Arguments]    ${plan}
    The Change Holds No Comment
    The Review Of The Plan Should Have Findings Open    ${plan}    1
    The Next Role Of The Plan Should Be    ${plan}    fixer
    The Session Of The Role Shows What It Is Given    fixer    ${plan}    14
    The Session Should Have Been Given    ${MUST}
    The Tracker Should Never Have Been Read
