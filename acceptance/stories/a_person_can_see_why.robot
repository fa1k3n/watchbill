*** Settings ***
Documentation     Story #819, a person can see why wb did what it did: what a plan's work starts from and how far behind it is, and at every stop the step that goes on from it.
Library           ../WbLibrary.py
Test Tags         story-819
Test Teardown     Close The Folder


*** Test Cases ***
A plan with no branch yet starts from origin's default branch where the local one is behind, and says so before it starts
    [Documentation]    Ongoing: #820 takes the newer of the two, and says the base on a line of every start. The case of 2026-12-14: the local main was four commits behind.
    [Tags]    ongoing    WB-STORY-143    WB-BUILD-518    WB-BUILD-521    WB-BUILD-523    WB-BUILD-524
    A Plan Of One Job, Brakes
    Origin Has Gone On By Commits That Main Does Not Have    4
    Ask Whether The Role Would Start    planner    brakes
    The Base Should Be Said As    origin/main    the shared main    up to date with the shared main
    The Base Should Be Said To Be As Last Seen
    No Line That Holds Should Show Git    base:

A start of a plan whose branch is behind says by how many commits, and is not refused for it
    [Documentation]    Ongoing: #820 says the base on a line of every start, and leaves bringing main in to the team.
    [Tags]    ongoing    WB-STORY-143    WB-BUILD-521    WB-BUILD-522    WB-BUILD-523    WB-BUILD-524
    A Plan Of One Job, Brakes
    The Branch Of The Plan Is Made From Main As It Is    brakes
    Origin Has Gone On By Commits That Main Does Not Have    4
    Ask Whether The Role Would Start    planner    brakes
    The Base Should Be Said As    main as it was    plan-brakes    4 commits behind the shared main
    The Base Should Be Said To Be As Last Seen
    No Line That Holds Should Show Git    base:
    No Check Should Block The Start For Its Base

A plan with no branch yet is not started where main and origin's main have parted
    [Documentation]    Ongoing: #820 refuses, in wb's own words. No command of wb brings the two together yet (#871), and the refusal says so; wb status says that the base is not known.
    [Tags]    ongoing    WB-STORY-143    WB-STORY-146    WB-BUILD-519    WB-BUILD-520    WB-STATUS-525    WB-CMD-429
    A Plan Of One Job, Brakes
    Origin Has Gone On By Commits That Main Does Not Have    4
    Main Has A Commit That Origin Does Not Have
    Ask Whether The Role Would Start    planner    brakes
    Exit Status Should Be    1
    The Start Should Be Blocked On One Line Saying    main here and the shared main have each changed since they last met    wb has no command
    No Line That Holds Should Show Git    main here and the shared main have each changed since they last met
    The Start As Json Should Be Blocked By The Check    base    planner    brakes    main here and the shared main have each changed since they last met
    Run Wb    status    brakes
    Exit Status Should Be    0
    One Line Should Hold    base: not known: main here and the shared main have each changed since they last met

wb status says what a plan's work started from and how far behind it is, as wb start says it
    [Documentation]    Ongoing: #821 adds the line base: to wb status <plan>, and behind <n> to the plan's line in the list.
    [Tags]    ongoing    WB-STORY-144    WB-STATUS-525    WB-STATUS-526    WB-CMD-422
    A Plan Of One Job, Brakes
    The Branch Of The Plan Is Made From Main As It Is    brakes
    Origin Has Gone On By Commits That Main Does Not Have    4
    Run Wb    status    brakes
    Exit Status Should Be    0
    The Base Should Be Said As    main as it was    plan-brakes    4 commits behind the shared main
    Run Wb    status
    Exit Status Should Be    0
    The Line Of The Plan Should Say    brakes    behind 4
    Ask Whether The Role Would Start    planner    brakes
    The Base Should Be Said As    main as it was    plan-brakes    4 commits behind the shared main

The JSON form of wb status gives the base of a plan and how far behind it is
    [Documentation]    Ongoing: #821 adds a field to the plan's line, in format 1.
    [Tags]    ongoing    WB-STORY-144    WB-STATUS-527
    A Plan Of One Job, Brakes
    ${plan}=    The Plan Named    brakes
    The Branch Of The Plan Is Made From Main As It Is    brakes
    Origin Has Gone On By Commits That Main Does Not Have    4
    Run Wb    status    ${plan}    --format    json
    Exit Status Should Be    0
    The Status As Json Should Give The Base    ${plan}    4

wb doctor warns of a main behind origin's until it is up to date
    [Documentation]    Ongoing: #822 adds the warning. No command of wb brings main up to date yet (#871), and the warning says so.
    [Tags]    ongoing    WB-STORY-145    WB-STORY-146    WB-CMD-423    WB-CMD-429
    A Repository Set Up, With A Runner And A Person Who May Sign
    Origin Has Gone On By Commits That Main Does Not Have    4
    Look At The Machine
    The Machine Should Be Warned On One Line Of    main here is 4 commits behind the shared main    wb has no command
    No Line That Holds Should Show Git    behind the shared main
    A Person Brings Main Up To Date
    Look At The Machine
    The Machine Should Not Be Warned Of    behind the shared main

wb doctor warns of a plan whose base is behind origin's main, and that wb has no command for it
    [Documentation]    Ongoing: #822 adds the warning, from the base that wb start and wb status say. No command of wb brings main in yet (#871).
    [Tags]    ongoing    WB-STORY-145    WB-CMD-422    WB-CMD-425    WB-CMD-429
    A Plan Of One Job, Brakes
    The Branch Of The Plan Is Made From Main As It Is    brakes
    Origin Has Gone On By Commits That Main Does Not Have    4
    Look At The Machine
    The Machine Should Be Warned On One Line Of    brakes    plan-brakes    4 commits    the shared main    wb has no command
    No Line That Holds Should Show Git    plan-brakes

wb doctor warns of a plan's file that names a requirement main holds with other words
    [Documentation]    Ongoing: #822 adds the warning. BRK-1 came to origin's main, for another issue, after the plan was written; BRK-2 is as it was, and is not warned of. Bringing main in does not mend the plan's file: the warning stays until the plan is planned again.
    [Tags]    ongoing    WB-STORY-145    WB-CMD-426
    A Repository Set Up, With A Runner And A Person Who May Sign
    The Team Keeps Its Requirements In    requirements/*.md
    The Team Has The File    requirements/brakes.md    | BRK-2 | The brake shall release within 100 ms. Issue: #1. |\\n
    Run Wb    plan    -b    brakes    -m    The brake controller holds its torque when the pedal is released.
    Exit Status Should Be    0
    ${plan}=    The Plan Named    brakes
    The Planner Wrote The File Of The Plan With    ${plan}    requirements
    ...    {id: BRK-1, text: The brake shall hold its torque., source: the first sentence}
    ...    {id: BRK-2, text: The brake shall release within 100 ms., source: the first sentence}
    The Branch Of The Plan Is Made From Main As It Is    brakes
    Origin Has Gone On By Commits That Main Does Not Have    4    requirements/brakes.md
    ...    | BRK-2 | The brake shall release within 100 ms. Issue: #1. |\\n| BRK-1 | The brake shall warn of a worn pad. Issue: #99. |\\n
    Look At The Machine
    The Machine Should Be Warned On One Line Of    brakes    BRK-1    wb start planner brakes
    The Machine Should Not Be Warned Of    BRK-2
    Main Of Origin Is Merged Into    plan-brakes
    Look At The Machine
    The Machine Should Be Warned On One Line Of    brakes    BRK-1    wb start planner brakes

A plan that waits for a person from an answer says the step in wb status, and wb takes it
    [Documentation]    Ongoing: #823 adds the hint. #796 and #799 built the wait and its end; the list says the wait and no step.
    [Tags]    ongoing    WB-STORY-146    WB-STATUS-528    WB-CMD-428
    A Plan That Waits For A Person From An Answer, Brakes
    FOR    ${words}    IN    status    status brakes
        @{words}=    Evaluate    $words.split()
        Run Wb    @{words}
        Exit Status Should Be    0
        Wb Should Hint At    wb plan edit brakes    wb accept brakes
    END
    The Editor Takes The Questions Out Of The File
    Run Wb    plan    edit    brakes
    Exit Status Should Be    0
    Run Wb    accept    brakes
    Exit Status Should Be    0

wb answer of a plan that waits for a person, with no question open, says the step that goes on
    [Documentation]    Ongoing: #823. Today it says only that no question is open.
    [Tags]    ongoing    WB-STORY-146    WB-ANSWER-334
    A Plan That Waits For A Person From An Answer, Brakes
    Run Wb    answer    brakes
    Exit Status Should Be    0
    Wb Should Hint At    wb plan edit brakes    wb accept brakes

wb answer that hands a step to a person names the person's step, not a start that wb refuses
    [Documentation]    Ongoing: #823. Today it names wb start planner, which #796 refuses while the plan waits.
    [Tags]    ongoing    WB-STORY-146    WB-ANSWER-335    WB-CMD-428
    A Plan Of One Job, Brakes
    ${plan}=    The Plan Named    brakes
    The Planner Asked Two Questions That A Person Acts On    ${plan}
    Run Wb    answer    brakes    q1    1    q2    1
    Exit Status Should Be    0
    Wb Should Hint At    wb plan edit brakes    wb accept brakes
    Wb Should Not Say    wb start planner

wb accept of a plan that waits for a person names the person's step, not a start that wb refuses
    [Documentation]    Ongoing: #823, its point 4. Today it names wb start planner, which #796 refuses while the plan waits.
    [Tags]    ongoing    WB-STORY-146    WB-TASK-354    WB-CMD-428    WB-CMD-430
    A Plan That Waits For A Person From An Answer, Brakes
    Run Wb    accept    brakes
    Exit Status Should Be    1
    Wb Should Refuse With The Step On The Next Line    accept    brakes waits for you    wb plan edit brakes    wb accept brakes
    Wb Should Not Say    wb start planner

A start of a plan that waits for a person is refused in one line, with the step on the next
    [Documentation]    Ongoing: #823. Today the step stands in brackets inside the one line of the refusal.
    [Tags]    ongoing    WB-STORY-146    WB-BUILD-527    WB-CMD-430
    A Plan That Waits For A Person From An Answer, Brakes
    Run Wb    start    planner    brakes
    Exit Status Should Be    1
    Wb Should Refuse With The Step On The Next Line    start    brakes waits for you    wb plan edit brakes    wb accept brakes

wb accept of a plan's file with questions says what is wrong in one line and the step on the next
    [Documentation]    Ongoing: #823, for the refusals of #725, which say both in one line today.
    [Tags]    ongoing    WB-STORY-146    WB-TASK-355    WB-TASK-356    WB-TASK-358    WB-CMD-430
    A Plan Of One Job, Brakes
    ${plan}=    The Plan Named    brakes
    The Planner Asked Two Questions In The File Of The Plan    ${plan}
    Run Wb    accept    brakes
    Exit Status Should Be    1
    Wb Should Refuse With The Step On The Next Line    accept    brakes has 2 questions open. Nothing written.    wb answer brakes
    The Person Answered Every Question Of The Plan    ${plan}
    Run Wb    accept    brakes
    Exit Status Should Be    1
    Wb Should Refuse With The Step On The Next Line    accept    the answers of brakes are not folded in yet. Nothing written.    wb start planner brakes

A plan with no file, and one not accepted, are refused in one line, with the step on the next
    [Documentation]    Ongoing: #823. Today each names its step inside the one line.
    [Tags]    ongoing    WB-STORY-146    WB-TASK-360    WB-BUILD-529    WB-CMD-430
    A Plan Of One Job, Brakes
    ${plan}=    The Plan Named    brakes
    Run Wb    accept    brakes
    Exit Status Should Be    1
    Wb Should Refuse With The Step On The Next Line    accept    the plan brakes waits for a person: its state is no file. Nothing written.    wb start planner brakes
    Run Wb    plan    edit    brakes
    Exit Status Should Be    1
    Wb Should Refuse With The Step On The Next Line    plan edit    brakes has no plan's file yet. Nothing opened.    wb start planner brakes
    No Line That Holds Should Show Git    brakes has no plan's file yet
    The Planner Wrote The File Of The Plan With No Questions    ${plan}
    Run Wb    start    tester    brakes
    Exit Status Should Be    1
    Wb Should Refuse With The Step On The Next Line    start    is not accepted. No prompt is handed out.    wb accept brakes

A plan with no file that waits for a person from an answer names the answer to amend, and wb takes it
    [Documentation]    Ongoing: #823. Today wb start names wb plan edit, which is refused as there is no file, and wb accept names wb start planner, which is refused as the plan waits.
    [Tags]    ongoing    WB-STORY-146    WB-STATUS-533    WB-ANSWER-336    WB-BUILD-527    WB-TASK-359    WB-CMD-428
    A Plan Of One Job, Brakes
    ${plan}=    The Plan Named    brakes
    The Planner Asked A Question That A Person Took On And Wrote No File    ${plan}
    FOR    ${words}    IN    status brakes    answer brakes
        @{words}=    Evaluate    $words.split()
        Run Wb    @{words}
        Wb Should Hint At    wb answer brakes --amend <question> <answer>
    END
    FOR    ${words}    IN    start planner    accept    plan edit
        @{words}=    Evaluate    $words.split()
        Run Wb    @{words}    brakes
        Exit Status Should Be    1
        Wb Should Refuse With The Step On The Next Line    ${words}[0]    brakes waits for you    wb answer brakes --amend <question> <answer>
        Wb Should Not Say    wb start planner brakes
        No Line That Holds Should Show Git    brakes waits for you
    END
    Run Wb    answer    brakes    --amend    q1    1    q2    1
    Exit Status Should Be    0
    Run Wb    status    brakes
    Exit Status Should Be    0
    Wb Should Not Say    waits for: person

After the fix of the last round of review, wb status says a step that goes on
    [Documentation]    Ongoing: #823. Today the plan's line says fixed, and no step: the check is a person's.
    [Tags]    ongoing    WB-STORY-146    WB-STATUS-529
    A Plan Of One Job, Brakes
    ${plan}=    The Plan Named    brakes
    The Planner Wrote The File Of The Plan With No Questions    ${plan}
    Run Wb    accept    brakes
    Exit Status Should Be    0
    The Branch Of The Plan Is Made From Main As It Is    brakes
    The Last Round Of Review Of The Accepted Plan Is Taken    ${plan}
    Run Wb    status    brakes
    Exit Status Should Be    0
    Wb Should Hint At    wb accept brakes    wb start reviewer brakes

An existing test that the accepted plan names is said as a person's step until a commit changes it
    [Documentation]    Ongoing: #823. A tester never changes an existing test, so a person does, and wb status says which and where. Two tests are in one file, and a commit changes the first alone.
    [Tags]    ongoing    WB-STORY-146    WB-STATUS-530    WB-STATUS-531
    A Plan Of One Job, Brakes, In A Repository With A Test
    ${plan}=    The Plan Named    brakes
    The Planner Wrote The File Of The Plan With    ${plan}    existing_tests_changed
    ...    'test_the_brake_holds: the torque it holds is another'
    ...    'test_the_brake_releases: the time it takes is another'
    Run Wb    accept    brakes
    Exit Status Should Be    0
    The Branch Of The Plan Is Made From Main As It Is    brakes
    Run Wb    status    brakes
    Exit Status Should Be    0
    One Line Should Hold    tests/test_brakes.c    test_the_brake_holds
    One Line Should Hold    tests/test_brakes.c    test_the_brake_releases
    Wb Should Hint At    wb start tester brakes
    A Person Commits On The Branch    plan-brakes    tests/test_brakes.c    void test_the_brake_holds(void)\\n{\\n\ \ hold(20);\\n}\\n\\nvoid test_the_brake_releases(void)\\n{\\n\ \ release(100);\\n}\\n
    Run Wb    status    brakes
    Exit Status Should Be    0
    No Line Should Hold    test_the_brake_holds
    One Line Should Hold    tests/test_brakes.c    test_the_brake_releases

wb status says that the work of a round has left the plan's branch, before a role is started
    [Documentation]    Ongoing: #826. Today the plan's line says that the coder is next, and nothing of the round. Round 2 is on the branch under another hash, as after a rebase, and is not said.
    [Tags]    ongoing    WB-STORY-146    WB-STORY-147    WB-STATUS-532    WB-BUILD-528    WB-CMD-429
    A Plan Whose First Round Of The Tester Has Left The Branch, Brakes
    Run Wb    status    brakes
    Exit Status Should Be    0
    One Line Should Hold    tester round 1    no longer    plan-brakes
    No Line Should Hold    tester round 2    no longer
    The Step Should Take The Round Back    brakes    tester    1
    No Line That Holds Should Show Git    no longer

The coder is refused where a tester's work has left the branch, with the step that takes that round back
    [Documentation]    Ongoing: #826. Today a start says it with the hash of a commit and no step, and wb start -n does not list it.
    [Tags]    ongoing    WB-STORY-146    WB-STORY-147    WB-BUILD-525    WB-BUILD-526
    A Plan Whose First Round Of The Tester Has Left The Branch, Brakes
    Ask Whether The Role Would Start    coder    brakes
    Exit Status Should Be    1
    The Start Should Be Blocked On One Line Saying    tester round 1    no longer    plan-brakes
    The Step Should Take The Round Back    brakes    tester    1
    The Start As Json Should Be Blocked By The Check    dropped    coder    brakes    tester round 1    plan-brakes

One round taken back alone no longer stops the coder, and the round after it still counts
    [Documentation]    Ongoing: #826 takes one round back with a signed record. A round whose work is on the branch is not taken back.
    [Tags]    ongoing    WB-STORY-147    WB-JOB-342    WB-JOB-343    WB-JOB-344    WB-JOB-345    WB-JOB-347    WB-BUILD-528
    A Plan Whose First Round Of The Tester Has Left The Branch, Brakes
    ${plan}=    The Plan Named    brakes
    ${before}=    The Tip Of The Ref Of The Plan    ${plan}
    Take The Round Back Alone    brakes    tester    1    The branch was moved onto main without it.
    Exit Status Should Be    0
    One Signed Record Should Have Come On The Plan That Holds    ${plan}    ${before}    [drop] tester round 1    The branch was moved onto main without it.
    The Rounds Of The Role That Count Should Be    ${plan}    tester    2
    The Rounds Of The Role That Count Should Be    ${plan}    planner    1
    Run Wb    status    brakes
    Exit Status Should Be    0
    Standard Output Should Contain    next: coder round 1 (wb start coder brakes)
    No Line Should Hold    tester round 1    no longer
    Ask Whether The Role Would Start    coder    brakes
    No Line Should Hold    blocked:    tester round 1
    ${before}=    The Tip Of The Ref Of The Plan    ${plan}
    Take The Round Back Alone    brakes    tester    2
    Exit Status Should Be    2
    Take The Round Back Alone    brakes    tester    2    Its work is on the branch.
    Exit Status Should Be    1
    ${after}=    The Tip Of The Ref Of The Plan    ${plan}
    Should Be Equal    ${after}    ${before}


*** Keywords ***
A Repository Set Up, With A Runner And A Person Who May Sign
    The Organisation Has A Runner Whose Session Ends With    0
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign And Answer Is Named
    Every Untracked File Is Committed

A Plan Of One Job, Brakes
    A Repository Set Up, With A Runner And A Person Who May Sign
    A Plan Of One Job    brakes

A Plan Of One Job, Brakes, In A Repository With A Test
    A Repository Set Up, With A Runner And A Person Who May Sign
    The Team Has The File    tests/test_brakes.c    void test_the_brake_holds(void)\\n{\\n\ \ hold(10);\\n}\\n\\nvoid test_the_brake_releases(void)\\n{\\n\ \ release(100);\\n}\\n
    A Plan Of One Job    brakes

A Plan That Waits For A Person From An Answer, Brakes
    A Plan Of One Job, Brakes
    ${plan}=    The Plan Named    brakes
    The Planner Asked Two Questions In The File Of The Plan    ${plan}
    A Person Took Both Questions Of The Plan On    ${plan}

A Plan Whose First Round Of The Tester Has Left The Branch, Brakes
    A Plan Of One Job, Brakes
    ${plan}=    The Plan Named    brakes
    The Planner Wrote The File Of The Plan With No Questions    ${plan}
    Run Wb    accept    brakes
    Exit Status Should Be    0
    The Branch Of The Plan Is Made From Main As It Is    brakes
    The Work Of The First Round Of The Tester Has Left The Branch    ${plan}    plan-brakes
