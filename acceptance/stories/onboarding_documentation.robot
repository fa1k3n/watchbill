*** Settings ***
Documentation     Story #501, onboarding documentation: the reference is published (#413).
Library           ../WbLibrary.py
Test Tags         story-501
Test Teardown     Close The Folder


*** Test Cases ***
The README links to the published reference
    [Documentation]    Ongoing: #413 publishes the reference on GitHub Pages, from main, and the README links to it.
    [Tags]    ongoing    WB-STORY-129    WB-PKG-192
    The Readme Should Link To    https://fa1k3n.github.io/watchbill/
