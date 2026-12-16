*** Settings ***
Documentation     Issue #827, a role that builds sees the files of the build, and wb says where a role cannot build and where a round ran no test.
...               It belongs to no story, so its tests carry no tag of one, and the storyboard lists them under the tests that name no story.
Library           ../WbLibrary.py
Test Tags         ongoing
Test Teardown     Close The Folder


*** Variables ***
${NO NEEDS}       wb accept: nothing checks that these lists build: add needs to watchbill.yml
${NOT BUILT}      wb accept: the tester does not build: its list leaves out 2 files that its tests need (it writes the tests and runs none)


*** Test Cases ***
The tester, the coder and the fixer see the files of the build, though no list names them
    [Documentation]    Ongoing: a view holds only the paths of the lists.
    [Tags]    WB-VIEW-440    WB-VIEW-444
    ${plan}=    An Accepted Plan Where Nothing Checks The Lists
    The View Of The Role Should Hold    tester    ${plan}    tests/test_brake.sh    Makefile    tools/flags.mk
    The View Of The Role Should Hold    coder    ${plan}    src/pedal.c    Makefile    tools/flags.mk
    The View Of The Role Should Hold    fixer    ${plan}    src/pedal.c    Makefile    tools/flags.mk
    The View Of The Role Should Not Hold    reviewer    ${plan}    Makefile

wb view says that a file is seen as a file of the build, read-only
    [Documentation]    Ongoing: wb view says that the file is out, as no list names it.
    [Tags]    WB-VIEW-445
    ${plan}=    An Accepted Plan Where Nothing Checks The Lists
    Why The Role Sees The Path Should Be Said As    coder    ${plan}    Makefile    in: build_files of watchbill.yml: Makefile, read-only
    Why The Role Sees The Path Should Be Said As    tester    ${plan}    Makefile    in: build_files of watchbill.yml: Makefile, read-only

A session reads the files of the build and cannot change them
    [Documentation]    Ongoing: the file is not in the view.
    [Tags]    WB-VIEW-440    WB-VIEW-442
    ${plan}=    An Accepted Plan Where Nothing Checks The Lists
    A Session Of The Tester Tries To Change The Makefile    ${plan}
    Standard Output Should Contain    check: ; sh tests/test_brake.sh
    Standard Output Should Contain    FLAGS = -O2
    Standard Output Should Not Contain    could-write
    Standard Output Should Not Contain    could-delete
    Standard Output Should Not Contain    could-replace

A plan whose fixer cannot build is refused, and a file of the build is not missing
    [Documentation]    Ongoing: needs is not held against the list of the fixer, so the plan's file is accepted.
    [Tags]    WB-TASK-380
    ${plan}=    A Plan Of A Project That Says What Its Files Need    coder=src/pedal.c,src/valve.c,src/units.h    fixer=src/valve.c,src/units.h
    Accept The File Of The Plan    ${plan}
    The Lists Should Be Refused For    fixer    tests/test_brake.sh    src/pedal.c
    Standard Error Should Not Contain    Makefile
    Standard Error Should Not Contain    coder:

A plan whose tester cannot build without the code is accepted, and wb says that the tester runs none
    [Documentation]    Ongoing: the plan's file is refused for the list of the tester. What src/brake.c needs is not counted, as it is no test.
    [Tags]    WB-TASK-381    WB-TASK-382
    ${plan}=    A Plan Of A Project That Says What Its Files Need
    Accept The File Of The Plan    ${plan}
    Exit Status Should Be    0
    Wb Should Have Said On A Line    ${NOT BUILT}

Where nothing checks that the lists build, wb accept says so to everyone
    [Documentation]    Ongoing: it is said only with -v.
    [Tags]    WB-TASK-383
    The Project Is Set Up
    The Project Does Not Say What Its Files Need To Build
    ${plan}=    A Plan With The Lists    coder=src/pedal.c    fixer=src/pedal.c
    Accept The File Of The Plan    ${plan}
    Exit Status Should Be    0
    Wb Should Have Said On A Line    ${NO NEEDS}

The end of a round holds the tests its session ran
    [Documentation]    Ongoing: wb reads no such file, and the end says nothing of tests.
    [Tags]    WB-BUILD-561    WB-BUILD-562
    ${plan}=    An Accepted Plan Where Nothing Checks The Lists
    A Session Of The Tester Says It Ran    ${plan}    make check    sh tests/test_brake.sh
    The End Of The Last Round Should Hold    ${plan}    tests run: make check    tests run: sh tests/test_brake.sh

A round that ran no test says so in its end and in wb status
    [Documentation]    Ongoing: the end says nothing of tests, and neither does wb status.
    [Tags]    WB-BUILD-563    WB-STATUS-560
    ${plan}=    An Accepted Plan Where Nothing Checks The Lists
    A Session Of The Tester Says It Ran    ${plan}
    The End Of The Last Round Should Hold    ${plan}    tests run: none
    Run Wb    status    ${plan}
    Standard Output Should Contain    ${SPACE * 4}tests: none run

wb status says of a round whose end holds no test that it ran none, on any machine
    [Documentation]    Ongoing: wb status does not read the line.
    [Tags]    WB-STATUS-560
    The Project Is Set Up
    A Plan Of One Job    brakes
    ${plan}=    The Plan Named    brakes
    The Plan Has A Branch Of Work    brakes
    The Tester Of The Plan Ended Its Round Saying Of Its Tests    ${plan}    tests run: none
    Run Wb    status    ${plan}
    Standard Output Should Contain    ${SPACE * 4}tests: none run

The repository of wb says what its own files need to build
    [Documentation]    Ongoing: its watchbill.yml has no needs.
    [Tags]    WB-BUILD-566
    The Needs Of This Repository Should Print For    src/view.rs    src    tests/common    share/watchbill
    The Needs Of This Repository Should Print For    tests/a_test_not_yet_there.rs    src    tests/common    share/watchbill
    The Needs Of This Repository Should Print For    docs/view.md

The repository of wb names every file of its build
    [Documentation]    Ongoing: without .cargo/config.toml cargo looks for the crates on the network, and a view that holds the rest does not build.
    [Tags]    WB-BUILD-567
    The Build Files Of This Repository Should Name    Cargo.toml    build.rs    .cargo/config.toml


*** Keywords ***
The Project Is Set Up
    The Organisation Has A Runner Whose Session Ends With    0
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign Is Named

A Plan With The Lists
    [Arguments]    @{reads}
    A Plan Of One Job    brakes
    ${plan}=    The Plan Named    brakes
    The Plan Has A Branch Of Work    brakes
    The Planner Wrote The File Of The Plan Where Each Role Reads    ${plan}    @{reads}
    RETURN    ${plan}

A Plan Of A Project That Says What Its Files Need
    [Documentation]    A plan that changes src/brake.c and the test, where the coder and the fixer read the rest of the code and the tester none of it, or as given. Its file is not accepted yet.
    [Arguments]    @{reads}
    The Project Is Set Up
    The Project Says What Its Files Need To Build
    IF    not $reads
        ${reads}=    Evaluate    ["coder=src/pedal.c,src/valve.c,src/units.h", "fixer=src/pedal.c,src/valve.c,src/units.h"]
    END
    ${plan}=    A Plan With The Lists    @{reads}
    RETURN    ${plan}

An Accepted Plan Where Nothing Checks The Lists
    The Project Is Set Up
    The Project Does Not Say What Its Files Need To Build
    ${plan}=    A Plan With The Lists    coder=src/pedal.c    fixer=src/pedal.c
    The Plan Is Accepted    ${plan}
    RETURN    ${plan}
