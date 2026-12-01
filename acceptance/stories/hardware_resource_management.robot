*** Settings ***
Documentation     Story #498, hardware resource management: resources held, queued and measured from records.
Library           ../WbLibrary.py
Test Tags         story-498
Test Teardown     Close The Folder


*** Test Cases ***
wb log of a resource with no record says so and ends with 0
    [Documentation]    Ongoing: #394 builds wb log --resource.
    [Tags]    ongoing
    In A Repository Set Up For Watchbill
    Run Wb    log    --resource    rig
    Exit Status Should Be    0
