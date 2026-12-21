Feature: The window's board

  Background:
    Given a store of my own, somewhere that is not the default place
    And nothing in it yet
    And a window of 1200 by 800

  Rule: The keys carry what the mouse carries

    @gui-shift-and-an-arrow-carry-the-card
    Scenario: shift and an arrow carry the chosen card to the next column
      Given I added a task titled "Write the spec" with the state "todo"
      When I open the window
      And I click the card "Write the spec"
      And I press "shift+right"
      Then task 1 is in the column "current"

  Rule: The mouse opens what it points at

    @gui-a-double-click-opens-the-task
    Scenario: a double-click on a card opens its task
      Given I added a task titled "Write the spec"
      When I open the window
      And I double-click the card "Write the spec"
      Then the form is open on task 1

  Rule: An empty column says so

    @gui-an-empty-column-says-nothing-is-here
    Scenario: a column with no card says nothing is here
      Given I added a task titled "Write the spec"
      When I open the window
      Then "TODO" says "Nothing here"
      And "BACKLOG" does not say "Nothing here"

  Rule: A form keeps its shape, whatever it holds

    @gui-a-field-keeps-its-width
    Scenario: a field keeps its width whatever it holds
      Given I added a task titled "Write the spec"
      And I edited task 1 with the labels "documentation" and "release-candidate"
      When I open the window
      And I double-click the card "Write the spec"
      Then the field "labels" is as wide as the field "objectives"

    @gui-the-form-keeps-its-size-from-tab-to-tab
    Scenario: the form keeps its size from tab to tab
      Given I added a task titled "Write the spec"
      When I open the window
      And I double-click the card "Write the spec"
      Then the form keeps its size through "cmd+t", "cmd+j" and "cmd+d"

    @gui-a-long-description-is-read-whole
    Scenario: a long description is read whole, the form scrolling to it
      Given I added a task titled "Write the spec" with 12 paragraphs
      When I open the window
      And I double-click the card "Write the spec"
      And I scroll down over the form 40 times
      Then every line of the field "description" is seen in the form

    @gui-a-description-typed-at-its-end-is-seen-whole
    Scenario: lines typed at the end of a description keep its whole box above the foot
      Given I added a task titled "Write the spec" with 3 paragraphs
      When I open the window
      And I double-click the card "Write the spec"
      And I put the keyboard on "description"
      And I press "cmd+down"
      And I type 20 lines
      Then the box of the field "description" is seen whole above the foot

  Rule: A form says what it holds, and keeps it

    @gui-the-form-says-it-saved
    Scenario: the form says when what was typed is saved
      Given I added a task titled "Write the spec"
      When I open the window
      And I double-click the card "Write the spec"
      And I put the keyboard on "title"
      And I type " now"
      And the window has looked at the store 2 times
      Then task 1 is called "Write the spec now"
      And the form says "Saved"

    @gui-e-opens-again-after-a-click-outside
    Scenario: e opens the task again after a click outside its form
      Given I added a task titled "Write the spec"
      When I open the window
      And I double-click the card "Write the spec"
      And I click outside the form
      Then the window is on the board
      When I press "e"
      Then the form is open on task 1

    @gui-the-form-holds-every-field
    Scenario: the form holds why a task is blocked and the time spent on it
      Given I added a task titled "Write the spec"
      When I open the window
      And I double-click the card "Write the spec"
      And I set the field "time spent" to "1h30m"
      And I set the field "because" to "the client"
      And I press "esc"
      Then task 1 has spent "1h30m"
      And task 1 is blocked because "the client"

    @gui-save-and-cancel-stand-at-the-foot
    Scenario: Save and Cancel stand at the foot of the form
      Given I added a task titled "Write the spec"
      When I open the window
      And I double-click the card "Write the spec"
      Then the foot of the form holds "Save" and "Cancel"

    @gui-cancel-puts-the-task-back
    Scenario: Cancel puts the task back as it was when its form opened
      Given I added a task titled "Write the spec"
      When I open the window
      And I double-click the card "Write the spec"
      And I put the keyboard on "title"
      And I type " now"
      And the window has looked at the store 2 times
      Then task 1 is called "Write the spec now"
      When I click "Cancel" at the foot of the form
      Then task 1 is called "Write the spec"
      And the window is on the board

    @window-cancel-keeps-what-changed-elsewhere
    Scenario: Cancel puts back what its form changed, never what changed elsewhere meanwhile
      Given I added a task titled "Write the spec"
      When I open the window
      And I double-click the card "Write the spec"
      And I put the keyboard on "title"
      And I type " now"
      And the window has looked at the store 2 times
      And elsewhere task 1 is put in "done" with "45m" spent
      And the window has looked at the store 2 times
      And I click "Cancel" at the foot of the form
      Then task 1 is called "Write the spec"
      And task 1 is in the column "done"
      And task 1 has spent "45m"

    @gui-trace-and-notes-offer-no-save
    Scenario: the trace and the notes of a task, which are read only, offer no Save
      Given I added a task titled "Write the spec"
      When I open the window
      And I double-click the card "Write the spec"
      And I click the tab "Trace"
      Then the foot of the form holds "Cancel"
      When I click the tab "Notes"
      Then the foot of the form holds "Cancel"

    @gui-a-card-tip-leaves-the-card-free
    Scenario: the tip of a card at rest stands clear of the card, so a double-click still opens it
      Given I added a task titled "Write the spec" with the paragraphs "Two columns and a band" and "Then the rest"
      And I added the step "Draft" to task 1
      When I open the window
      And I rest the pointer on the card "Write the spec"
      Then the tip of "Write the spec" stands clear of its card
      When I double-click the card "Write the spec"
      Then the form is open on task 1

    @window-the-tip-names-every-label
    Scenario: the tip of a card that leaves labels out names every label it carries
      Given I added a task titled "Write the spec"
      And I edited task 1 with the labels "backend", "sprint-172" and "docs"
      When I open the window
      And I rest the pointer on the card "Write the spec"
      Then the tip says "backend, docs, sprint-172" under "labels"

    @gui-a-card-in-focus-wears-its-mark
    Scenario: the card in focus wears the focus mark, and its form says so
      Given I added a task titled "Write the spec"
      And I added a task titled "Read the brief"
      And task 1 is in focus
      When I open the window
      Then the card "Write the spec" wears the focus mark
      And the card "Read the brief" wears no focus mark
      When I double-click the card "Write the spec"
      Then the head of the form says "In focus"
      And "In focus" stands level with the title "Write the spec", no wider than its words
      When I press "esc"
      And I double-click the card "Read the brief"
      Then the head of the form says nothing of the focus

  Rule: The card carried follows the pointer

    @gui-the-card-carried-follows-the-pointer
    Scenario: the card carried follows the pointer, and the line says where it lands
      Given I added a task titled "First" with the state "todo"
      And I added a task titled "Second" with the state "todo"
      When I open the window
      And I carry the card "Second" over "First"
      Then a ghost of the card "Second" follows the pointer
      When I let the card go
      Then "TODO" reads "Second", "First"

  Rule: A panel open over the board holds the wheel

    @gui-the-board-holds-still-under-a-panel
    Scenario: the wheel over the settings does not scroll the board under them
      Given I added 6 tasks to "watching"
      When I open the window
      And I press "cmd+,"
      And I scroll down over the lane "watching"
      Then the lane "watching" is not scrolled

  Rule: Every card of the board is as tall as the others

    @gui-every-card-is-as-tall-as-the-others
    Scenario: a card with a long title is as tall as a card with a short one
      Given I added a task titled "Short" with the state "todo"
      And I added a task titled "A title so long that it takes three lines or more in a column of the board, and then some words again" with the state "todo"
      And I added a task titled "Waits" with the state "blocked"
      And I added a task titled "A title so long that it takes two lines in a lane, and then some words again" with the state "blocked"
      When I open the window
      Then every card of "todo" is as tall as the others
      And every card of "blocked" is as tall as the others

    @gui-a-card-that-comes-back-shows-its-number-whole
    Scenario: a card that comes back, its rule on a line of its own, still shows its number whole
      Given recurrence is on in the window
      And I added a task titled "A title long enough to take two lines in a column of the board" coming back "every 10 days after done"
      When I open the window
      Then the card "A title long enough to take two lines in a column of the board" shows its number whole

  Rule: The form takes as many labels as it is given

    @gui-the-form-takes-several-new-labels
    Scenario: two labels made from the list are both carried, under the names they will have
      Given I added a task titled "Write the spec"
      When I open the window
      And I click the card "Write the spec"
      And I choose "Edit"
      And I click the field "labels"
      And I type "Sp26 21"
      Then the list offers to create "sp26-21"
      When I press "enter"
      And I type "front"
      And I press "enter"
      Then the field "labels" reads "front sp26-21"
      And task 1 carries the labels "front, sp26-21"

    @gui-the-form-offers-only-the-labels-a-task-takes
    Scenario: a label kept for objectives is not offered to a task
      Given I added a task titled "Write the spec"
      And the label "area" is kept for objectives
      When I open the window
      And I click the card "Write the spec"
      And I choose "Edit"
      And I click the field "labels"
      Then the list does not offer "area"

    @gui-return-takes-what-is-ticked
    Scenario: ⏎ takes what space ticked and closes the list, esc puts it back
      Given I added a task titled "Write the spec"
      And I added a task titled "Ship it" in "todo" at the priority "normal" carrying the label "backend"
      And I added a task titled "Test it" in "todo" at the priority "normal" carrying the label "front"
      When I open the window
      And I click the card "Write the spec"
      And I choose "Edit"
      And I put the keyboard on "labels"
      And I press "enter"
      And I press "space"
      And I press "enter"
      Then no list is open
      And the field "labels" reads "backend"
      When I press "enter"
      And I press "down"
      And I press "space"
      And I press "esc"
      Then no list is open
      And the field "labels" reads "backend"

  Rule: The time page says what the time went to

    @gui-a-day-alone-draws-its-cards
    Scenario: a day shown alone draws the card of each task worked, beside its time
      Given I added a task titled "Write the spec"
      And I added a task titled "Ship the board"
      And I spent "1h" on task 1 on "2026-09-30"
      And I spent "2h" on task 2 on "2026-09-30"
      And I spent "10m" on each of 30 other tasks on "2026-09-30"
      And today is "2026-09-30"
      When I open the window
      And I click the tab "TIME"
      And I click "Day" on the time page
      Then the card "Ship the board" is drawn whole
      And the card "Write the spec" is drawn whole

  Rule: A workspace wears its colour as a label

    @gui-a-workspace-wears-its-label
    Scenario: the pill and the switcher show the workspace as a label
      Given the workspace "work", the default
      When I open the window on the workspace "work"
      Then the pill shows "work" as a label
      When I click the pill of the workspace "work"
      Then the switcher shows "work" as a label

    @window-a-new-workspace-refused-stays-asked
    Scenario: a name cairn does not take is said in the dialog, and Cancel makes nothing
      Given the workspace "work", the default
      When I open the window on the workspace "work"
      And I click the pill of the workspace "work"
      And I click "New workspace…"
      And I type "My Garden"
      And I click "Create"
      Then the window says "lowercase"
      When I click "Cancel"
      Then the window is on the board

    @window-a-new-workspace-kept-in-the-data-folder
    Scenario: a new workspace with no folder said is kept in cairn's data folder
      Given the workspace "work", the default
      When I open the window on the workspace "work"
      And I click the pill of the workspace "work"
      And I click "New workspace…"
      And I type "garden"
      And I click "Create"
      Then the workspace "garden" is in cairn's data folder

  Rule: A setting is changed by the control of its kind

    @gui-a-setting-yes-or-no-is-a-switch
    Scenario: a setting true or false is a switch, flipped by a click
      When I open the window
      And I press "cmd+,"
      And I click the tab "This board"
      Then the switch "Series" is off
      When I click the switch "Series"
      Then the switch "Series" is on
      And the setting "series.on" is "true"

    @window-a-column-is-renamed-and-a-stopped-one-deleted
    Scenario: the board shows the name given to a column, and a deleted column is gone
      Given I added a task titled "Write the spec" with the state "todo"
      And the setting "columns.todo.name" is "Next" on this board
      And the setting "columns.watching.on" is "false" on this board
      When I open the window
      Then the column heads read "Backlog 0", "Next 1", "Current 0", "Done 0"
      And the board says nothing of "WATCHING"

    @window-a-column-holding-tasks-is-not-deleted
    Scenario: a stopped column that holds a task is not deleted, and the window says why
      Given I added a task titled "Release pipeline" with the state "watching"
      When I open the window
      And I press "cmd+,"
      And I click the tab "This board"
      And I click the field "Find a setting…"
      And I type "watching"
      And I click the switch "Column watching"
      Then the switch "Column watching" is on
      And the row "columns.watching.on" says "The column holds tasks"

    @gui-a-setting-of-words-is-a-list
    Scenario: a setting of a few words is a list of them, each said in the person's language
      When I open the window
      And I press "cmd+,"
      And I click the tab "This board"
      And I open the list "Time page"
      Then the list offers "Shown", "Hidden" and "Off"
      When I choose "Hidden" in the list "Time page"
      Then the setting "pages.time" is "hidden"

    @gui-the-card-carried-is-a-slider
    Scenario: the transparency of the card carried is a slider that says its percent
      When I open the window
      And I press "cmd+,"
      And I click the tab "Me"
      Then the slider "Transparency of the card carried" stands at 60, said "60 %"
      When I set the slider "Transparency of the card carried" to 40
      Then the setting "window.ghost" is "40"

    @gui-the-workspace-colour-is-a-swatch
    Scenario: the workspace colour is one of the fourteen label colours, chosen by a click
      When I open the window
      And I press "cmd+,"
      And I click the tab "This board"
      Then the settings offer 14 swatches
      When I click the swatch "teal"
      Then the setting "workspace.colour" is "teal"

  Rule: A row of the settings says what it does, and does it at once

    @gui-settings-rows-in-sections
    Scenario: the rows stand under their sections, each named over what it does, its key under the pointer
      When I open the window
      And I press "cmd+,"
      Then the sections read "Look", "Tabs", "Time", "Agent"
      And the row "window.keep_sizes" is named "Keep sizes" over "Each window keeps the sizes you give its columns."
      When I rest the pointer on the row "window.keep_sizes"
      Then the row "window.keep_sizes" is named "Keep sizes" over "window.keep_sizes"

    @gui-settings-the-board-has-its-sections
    Scenario: the settings of the board stand under the sections they belong to
      When I open the window
      And I press "cmd+,"
      And I click the tab "This board"
      Then the sections read "Look", "Tabs", "Time", "Archive", "Agent"

    @gui-settings-a-slider-moves-by-five
    Scenario: the arrows move a slider by five, each step written
      When I open the window
      And I press "cmd+,"
      And I click the middle of the slider "Transparency of the card carried"
      Then the setting "window.ghost" is "55"
      When I press "right"
      Then the setting "window.ghost" is "60"
      When I press "left" 2 times
      Then the setting "window.ghost" is "50"

    @gui-settings-a-field-is-written-on-enter
    Scenario: a field is written on enter, and a value it does not take is said under its row and not written
      When I open the window
      And I press "cmd+,"
      And I click the tab "Me"
      And I set the field "Find a setting…" to "focus"
      And I set the field "Focus session" to "1 hour"
      And I press "enter"
      Then the row "focus.session" says "A focus session lasts a duration"
      And the setting "focus.session" is ""
      When I set the field "Focus session" to "45m"
      And I press "enter"
      Then the setting "focus.session" is "45m"
      And the row "focus.session" says nothing is refused

    @gui-settings-a-switch-changes-the-window-at-once
    Scenario: a switch changes the window at once
      When I open the window
      And I press "cmd+,"
      And I click the tab "This board"
      And I click the switch "Series"
      Then the window offers the tab "Series"

    @gui-settings-the-theme-is-worn-as-it-is-walked
    Scenario: the theme chooser wears each theme as the keyboard walks it, enter keeps one, esc goes back
      When I open the window
      And I press "cmd+,"
      And I click the control of "window.theme"
      Then the panel is headed "Theme"
      When I walk the theme chooser to "nord"
      Then the window wears "nord"
      And the setting "window.theme" is "default"
      When I press "esc"
      Then the window wears "default"
      And the panel is headed "Settings"
      When I click the control of "window.theme"
      And I walk the theme chooser to "gruvbox-dark"
      And I press "enter"
      Then the window wears "gruvbox-dark"
      And the setting "window.theme" is "gruvbox-dark"
      And the panel is headed "Settings"

    @window-settings-a-theme-clicked-is-kept
    Scenario: a theme clicked is worn and kept at once; the one in force is marked
      When I open the window
      And I press "cmd+,"
      And I click the control of "window.theme"
      Then the choice "default" is in force
      When I click the choice "nord"
      Then the window wears "nord"
      And the setting "window.theme" is "nord"
      And the choice "nord" is in force
      And the panel is headed "Theme"
      When I press "esc"
      Then the panel is headed "Settings"
      And the window wears "nord"
      And the row "window.theme" says "nord"
      When I click "Use the shared value" on the row "window.theme"
      Then the row "window.theme" says "default"
      And the window wears "default"

    @window-settings-an-intro-clicked-is-kept
    Scenario: an intro clicked is played and kept at once; the setting says the default
      Given the workspace "home", the default
      And the workspace "home" holds a task titled "Write the spec"
      When I open the window on the workspace "home"
      And I press "cmd+,"
      Then the row "window.intro" says "default · Ripple from the focus"
      When I click the control of "window.intro"
      Then the choice "ripple" is in force
      When I click the choice "deck"
      Then the board is arriving by "deck"
      And the setting "window.intro" is "deck"
      And the choice "deck" is in force
      When I press "esc"
      Then the panel is headed "Settings"
      And the row "window.intro" says "Dealt from the deck"

    @window-settings-a-slider-says-its-value-as-it-moves
    Scenario: the slider says its value while it moves, and writes it where it is let go
      When I open the window
      And I press "cmd+,"
      And I hold the slider "Transparency of the card carried" at its start
      Then the row "window.ghost" says "20 %"
      And the setting "window.ghost" is "60"
      When I let go of the slider "Transparency of the card carried"
      Then the setting "window.ghost" is "20"

  Rule: A setting says the level its value comes from, and is set or let go at each level

    @gui-settings-set-here-copies-the-value-in-force
    Scenario: a value that comes from another level is set here with the value it has
      Given the setting "time.weekends" is "hidden" for me
      When I open the window
      And I press "cmd+,"
      And I set the field "Find a setting…" to "time.weekends"
      Then the row "time.weekends" says "me"
      When I click "Set here" on the row "time.weekends"
      Then the setting "time.weekends" is "hidden" on this device
      And the row "time.weekends" says "this device"

    @gui-settings-the-shared-value-answers-again
    Scenario: the shared value takes a setting out of this level, and the level under it answers again
      Given the setting "pages.time" is "off" on this device
      When I open the window
      And I press "cmd+,"
      And I set the field "Find a setting…" to "pages.time"
      And I click "Use the shared value" on the row "pages.time"
      Then the setting "pages.time" is "on" by default
      And the window offers the tab "Time"

    @gui-settings-a-choice-is-written-at-the-level-chosen
    Scenario: a choice of words made for me is written for me
      When I open the window
      And I press "cmd+,"
      And I click the tab "Me"
      And I set the field "Find a setting…" to "pages.time"
      And I open the list "Time page"
      And I choose "Hidden" in the list "Time page"
      Then the setting "pages.time" is "hidden" for me

  Rule: The settings show where the board and its notes are kept

    @gui-settings-the-notes-move-on-a-click
    Scenario: the notes folder is changed in the settings, and the notes left behind move on a click
      Given the board is the workspace "home"
      And I added a task titled "Write the spec"
      And the notes of task 1 hold an entry
      When I open the window
      And I press "cmd+,"
      And I click the tab "This board"
      And I scroll to the foot of the settings
      Then the settings show the folder of the board
      When I name a notes folder of their own
      And I scroll to the foot of the settings
      Then the settings say the notes are still where they were
      When I click "Move them"
      Then the notes of task 1 are in the folder of their own
      And the settings say nothing of notes left behind

    @gui-settings-the-notes-are-left-on-a-click
    Scenario: the notes left behind are left where they are on a click
      Given the board is the workspace "home"
      And I added a task titled "Write the spec"
      And the notes of task 1 hold an entry
      When I open the window
      And I press "cmd+,"
      And I click the tab "This board"
      And I scroll to the foot of the settings
      And I name a notes folder of their own
      And I scroll to the foot of the settings
      And I click "Leave them"
      Then the settings say nothing of notes left behind
      And the notes of task 1 are where they were

  Rule: A setting this cairn cannot read leaves the board as it was drawn

    @gui-settings-unreadable-keep-the-last-good
    Scenario: a setting that cannot be read leaves the board and its pages as they were, said until it reads
      Given the pages turned off are "time"
      And I added a task titled "Write the spec"
      When I open the window
      And the settings of this device are written by hand with "pages.time" as "hiden"
      And the window looks again
      And the window looks again
      Then the window tells why "pages.time" cannot be read
      And the card "Write the spec" is drawn whole
      And the window does not offer the tab "Time"
      When I press "cmd+,"
      And I set the field "Find a setting…" to "pages.time"
      And I open the list "Time page"
      And I choose "Shown" in the list "Time page"
      Then the window tells nothing is wrong
      And the window offers the tab "Time"

  Rule: The filters and the search are taken away together

    Background:
      Given I added a task titled "Write the spec" in "todo" at the priority "high" carrying the label "backend"
      And I added a task titled "Ship it" in "current" at the priority "high" carrying the label "sprint"

    @gui-clear-takes-the-filters-and-the-search
    Scenario: Clear, beside the pills, takes every filter and the search away
      When I open the window
      And I set the filter "priority" to "high"
      And I press "esc"
      And I press "/"
      And I type "spec"
      And I press "enter"
      And I click the pill "Clear"
      Then the board says it is filtered by ""
      And no search is kept
      And "current" carries "Ship it"

    @gui-esc-on-a-search-goes-back-to-the-board
    Scenario: esc on a search takes it away and goes back to the board
      When I open the window
      And I press "/"
      And I type "spec"
      And I press "esc"
      Then the window is on the board
      And no search is kept
      And "current" carries "Ship it"

  Rule: A panel moves, resizes and closes as a window does

    @gui-a-panel-moves-by-its-ground
    Scenario: a panel moves with the pointer dragged from its ground
      When I open the window
      And I press "cmd+,"
      And I drag the panel from a place that holds no text 80 to the right and 40 down
      Then the panel stands 80 to the right and 40 lower than it opened

    @gui-a-form-moves-by-its-ground
    Scenario: the form of a task moves with the pointer dragged from its ground
      Given I added a task titled "Write the spec"
      When I open the window
      And I double-click the card "Write the spec"
      And I drag the form from a place that holds no text 80 to the right and 10 down
      Then the form stands 80 to the right and 10 lower than it opened

    @gui-a-panel-stays-inside-the-window
    Scenario: a panel dragged past the edge of the window stays inside it
      When I open the window
      And I press "cmd+,"
      And I drag the panel from a place that holds no text 3000 to the right and 3000 down
      Then the panel stands inside the window

    @gui-a-panel-resizes-by-its-grip
    Scenario: a panel is resized by its grip
      Given I added a task titled "Write the spec"
      When I open the window
      And I double-click the card "Write the spec"
      And I drag the form's grip 60 to the left and 30 up
      Then the form is 60 narrower and 30 shorter than it opened

    @gui-a-click-outside-closes-the-settings
    Scenario: a click outside the settings closes them
      When I open the window
      And I press "cmd+,"
      And I click outside the panel
      Then no panel is open

    @window-the-line-keys-of-a-terminal-edit-a-field
    Scenario: ⌃A, ⌃E, ⌃K and ⌃U edit a field as in a terminal
      When I open the window
      And I press "cmd+n"
      And I type "Plan the week"
      And I press "ctrl+a"
      And I type "Now: "
      Then the field "title" reads "Now: Plan the week"
      When I press "ctrl+k"
      Then the field "title" reads "Now: "
      When I type "ship it"
      And I press "ctrl+a"
      And I press "ctrl+e"
      And I type "!"
      Then the field "title" reads "Now: ship it!"
      When I press "left"
      And I press "ctrl+u"
      Then the field "title" reads "!"

    @window-a-task-hidden-until-a-day-waits-off-the-board
    Scenario: a task hidden until a day is off the board, counted in its column, and shown by a click
      Given I added a task titled "Renew the domain" due "+30d" hidden until "15d"
      And I added a task titled "Write the spec"
      When I open the window
      Then the board says nothing of "Renew the domain"
      And the column "BACKLOG" says "1" waits
      When I click what waits in the column "BACKLOG"
      Then the card "Renew the domain" is drawn whole
      And the board says nothing of "Write the spec"
      And the board shows the pill "Hidden until a day"

    @window-the-form-hides-a-task-until-a-day
    Scenario: the form hides a task until a day
      Given I added a task titled "Call the bank"
      When I open the window
      And I double-click the card "Call the bank"
      And I set the field "Hidden until" to "+3d"
      And I press "esc"
      Then the board says nothing of "Call the bank"
      And the column "BACKLOG" says "1" waits

    @gui-a-new-task-left-asks-first
    Scenario: a new task left asks first, kept as a draft or thrown away, and Cancel keeps nothing
      When I open the window
      And I press "cmd+n"
      And I type "Plan the week"
      And I click outside the panel
      Then the panel is headed "Throw away what you typed?"
      When I choose "Keep as a draft"
      Then there are no tasks
      When I press "cmd+n"
      Then the window asks to pick up the task left unsaved
      When I choose "Pick it up"
      And I click outside the panel
      And I choose "Throw away"
      And I press "cmd+n"
      Then the window is on the form
      And the field "title" reads ""
      When I type "Plan the week"
      And I choose "Cancel"
      And I press "cmd+n"
      Then the window is on the form

    @gui-a-new-task-left-keeps-its-form
    Scenario: a new task left can be edited on, as it is
      When I open the window
      And I press "cmd+n"
      And I type "Plan the week"
      And I click outside the panel
      And I choose "Keep editing"
      Then the window is on the form
      And the field "title" reads "Plan the week"
      When I click outside the panel
      And I press "esc"
      Then the window is on the form
      And the field "title" reads "Plan the week"

    @gui-a-name-typed-is-not-thrown-away-unasked
    Scenario: a click outside a panel holding a name typed asks first
      When I open the window
      And I choose "Save as a view…"
      And I type "mine"
      And I click outside the panel
      Then the panel is headed "Throw away what you typed?"
      When I choose "Keep it"
      Then the panel is open
      When I click outside the panel
      And I choose "Throw away"
      Then no panel is open

  Rule: The Agents page shows the Claude sessions running

    @gui-a-session-opens-the-task-it-holds
    Scenario: the card of a session opens the task it holds
      Given I added a task titled "Write the spec" with the state "current"
      And a Claude session "packaging" holds task 1 and waits for me
      When I open the window
      And I click the tab "AGENTS"
      And I choose "Open task"
      Then the form is open on task 1

    @gui-the-keys-walk-the-sessions
    Scenario: g a goes to the sessions, an arrow chooses one, o opens its task
      Given I added a task titled "Write the spec" with the state "current"
      And a Claude session "packaging" holds task 1 and waits for me
      When I open the window
      And I press "g"
      And I press "a"
      Then the tab is "AGENTS"
      When I press "down"
      And I press "o"
      Then the form is open on task 1

    @window-the-tokens-a-session-spent-are-said
    Scenario: the tokens a session spent are said on its card, in its task's tip and on its objective
      Given I added an objective titled "Ship"
      And I added a task titled "Write the spec" with the state "current" serving objective 1
      And a Claude session "packaging" holds task 1 and waits for me
      And its transcript spent 1240000 tokens in and 86000 out
      When I open the window
      And I rest the pointer on the card "Write the spec"
      Then the tip says "1.24M in · 86k out · 1 session" under "tokens"
      When I click the tab "AGENTS"
      Then the window says "Spent 1.24M in · 86k out"
      When I click the tab "OBJECTIVES"
      Then the window says "Tokens: 1.24M in · 86k out · 1 session"

    @window-agents-of-other-workspaces-wrap
    Scenario: many agents of other workspaces wrap and each card shows whole
      Given 7 agents of other workspaces are working
      And a window of 900 by 600
      When I open the window
      And I click the tab "AGENTS"
      Then every card is whole across the window

    @window-nothing-passes-the-window
    Scenario Outline: on each page, nothing passes the side of the window
      Given I added an objective titled "Ship the packaging spec for the whole team this quarter"
      And I added a task titled "Write the packaging spec with every case the team found" with the state "current" serving objective 1
      And 4 agents of other workspaces are working
      And a window of <wide> by 600
      When I open the window
      Then on each page, nothing passes the side of the window

      Examples:
        | wide |
        | 1280 |
        | 900  |
        | 760  |

  Rule: A page turned off in the settings is not drawn

    @window-every-page-off-is-an-empty-window
    Scenario: every page turned off opens a window that says so and leads to the settings
      Given the pages turned off are "tasks, objectives, time, agents"
      When I open the window
      Then the window says every page is turned off
      And the menu bar offers "Settings…"
      And the menu bar offers no "Help", "Update…", "About cairn"
      When I press "cmd+n"
      Then the window is on the board
      When I click the offer to open the settings
      Then the panel is headed "Settings"
      When I press "esc"
      And I press "cmd+,"
      Then the panel is headed "Settings"

  Rule: A right click says what can be done to the card under it

    @window-a-card-menu-acts
    Scenario: the menu of a card offers what can be done to it, and a line clicked is done
      Given I added a task titled "Write the spec" with the state "todo"
      When I open the window
      And I right-click the card "Write the spec"
      Then the menu offers "Open", "New linked task", "Move to…", "Priority…", "Labels…", "Archive", "Focus", "Drop…", "Delete…"
      When I click "Focus" in the menu
      Then task 1 is in focus
      And the window is on the board
      When I right-click the card "Write the spec"
      Then the menu offers "Open", "New linked task", "Move to…", "Priority…", "Labels…", "Archive", "Unfocus", "Drop…", "Delete…"

    @window-a-recurring-card-menu-skips-it
    Scenario: the menu of a card that comes back skips it, and its series makes the next
      Given recurrence is on in the window
      And I added a task titled "Stand-up" coming back "every day"
      When I open the window
      And I right-click the card "Stand-up"
      Then the menu offers "Open", "New linked task", "Move to…", "Priority…", "Labels…", "Archive", "Focus", "Skip this one", "Drop…", "Delete…"
      When I click "Skip this one" in the menu
      Then task 1 is archived
      And task 2 is in the column "todo"

    @window-a-card-menu-opens-a-linked-task
    Scenario: a card's menu opens a new task linked to it, its title typed in the command bar
      Given I added a task titled "Ship it" with the state "done"
      When I open the window
      And I right-click the card "Ship it"
      And I click "New linked task" in the menu
      And I type "It does not hold"
      And I press "enter"
      Then task 2 is linked to task 1

  Rule: The tasks of a file are added from the window

    @window-a-file-adds-its-tasks
    Scenario: ⌘O adds the tasks of a file named in the window
      Given I added a task titled "Write the spec"
      And a file of my own exported from a store with a task titled "Ship it"
      When I open the window
      And I press "cmd+o"
      And I pick that file in the dialog
      And I press "esc"
      Then the window is on the board
      And "BACKLOG" carries "Ship it"
      And "BACKLOG" carries "Write the spec"

  Rule: A key does what the bar offers, where the bar offers it

    @window-tab-walks-the-pages
    Scenario: tab moves to the next page and shift+tab to the one before, round the four
      When I open the window
      Then the tab is "TASKS"
      When I press "tab"
      Then the tab is "OBJECTIVES"
      When I press "shift+tab"
      Then the tab is "TASKS"
      When I press "shift+tab"
      Then the tab is "AGENTS"

    @window-a-narrow-bar-keeps-its-line
    Scenario: at the narrowest window the bar keeps its line, each hint its key alone
      Given a window of 720 by 560
      And I added a task titled "Write the spec"
      When I open the window
      And I press "right"
      Then the command bar reads "#1 · Write the spec"
      And the bar's line has room to be read
      And every hint of the bar is its key alone, inside the window

  Rule: A card says what matters about its task

    @window-a-day-close-enough-is-on-the-card
    Scenario: a deadline close enough to matter is written on the card, in days
      Given I added a task titled "Write the spec"
      And I edited task 1 with the deadline "+2d"
      When I open the window
      Then the card "Write the spec" says "2d"

    @window-labels-left-out-are-counted
    Scenario: a card shows two labels at most, and counts the others in a pill
      Given I added a task titled "Write the spec"
      And I edited task 1 with the labels "doc" and "spec"
      And I edited task 1 with the labels "sprint" and "review"
      When I open the window
      Then the card "Write the spec" counts the labels it leaves out in a pill with no ring

  Rule: The fixtures fill the Time page

    @window-the-fixtures-fill-the-time-page
    Scenario: the time the fixtures spent is on the Time page
      Given the store holds the fixtures
      When I open the window
      And I click the tab "TIME"
      Then the time page holds the card "Write the packaging spec"

  Rule: The menu bar names the window's menu apart from the application's

    @window-the-menu-is-not-named-cairn
    Scenario: the window's menu is named Options, not cairn again
      When I open the window
      Then the window's menu is named "Options"

  Rule: What opens on a click looks like a button

    @window-the-month-and-year-are-buttons
    Scenario: the month and the year at the head of the Time page are drawn as buttons
      When I open the window
      And I click the tab "TIME"
      And I click "Month" on the time page
      Then "the month" and "the year" of the time page are drawn as buttons

  Rule: The arrows walk the command bar and the board

    @window-the-arrows-walk-the-values
    Scenario: the arrows walk the values m offers, and enter takes one
      Given I added a task titled "Write the spec"
      When I open the window
      And I click the card "Write the spec"
      And I press "m"
      And I press "down"
      And I press "enter"
      Then "CURRENT" carries "Write the spec"

    @window-the-chosen-card-stays-in-sight
    Scenario: the card the arrows choose is always in sight
      Given a window of 1000 by 600
      And I added 12 tasks to "todo"
      When I open the window
      And I click the card "todo 1"
      And I press "down" 11 times
      Then the chosen card is in sight
      When I press "up" 5 times
      Then the chosen card is in sight

  Rule: Backspace and delete delete what is chosen

    @window-backspace-deletes
    Scenario: backspace deletes the chosen card into the trash, and delete does the same
      Given I added a task titled "Write the spec"
      And I added a task titled "Ship it"
      When I open the window
      And I click the card "Write the spec"
      And I press "backspace"
      Then "BACKLOG" does not carry "Write the spec"
      When I click the card "Ship it"
      And I press "delete-forward"
      Then "BACKLOG" does not carry "Ship it"

  Rule: The labels are a tab of the settings

    Scenario: many labels are a tab of the settings, inside the window
      Given a window of 1000 by 600
      And I made 40 labels
      When I open the window
      And I press "shift+l"
      Then the panel is headed "Labels"
      And the panel stands inside the window
      When I press "cmd+,"
      Then the panel is headed "Labels"

  Rule: The menu of a card gathered acts on every card gathered

    Scenario: delete in the menu of a card gathered deletes every card gathered
      Given I added a task titled "Write the spec"
      And I added a task titled "Ship it"
      And I added a task titled "Keep it"
      When I open the window
      And I click the card "Write the spec"
      And I ⌘-click the card "Ship it"
      And I right-click the card "Ship it"
      And I click "Delete…" in the menu
      Then the window is asking
      When I press "enter"
      Then "BACKLOG" does not carry "Write the spec"
      And "BACKLOG" does not carry "Ship it"
      And "BACKLOG" carries "Keep it"

  Rule: One field searches and commands

    Scenario: the search is typed in the command bar, and the board follows each letter
      Given I added a task titled "Write the spec"
      And I added a task titled "Ship it"
      When I open the window
      And I press "/"
      Then the command bar is open
      When I type "spec"
      Then the search reads "spec"
      And the command bar offers "Keep the search “spec”" first
      And "BACKLOG" does not carry "Ship it"
      When I press "enter"
      Then the search "spec" is kept as a pill

    Scenario: esc puts back the search there was before the command bar opened
      Given I added a task titled "Write the spec"
      And I added a task titled "Ship it"
      When I open the window
      And I press "cmd+f"
      And I type "ship"
      And I press "enter"
      And I press "cmd+f"
      And I type "x"
      Then "BACKLOG" does not carry "Ship it"
      When I press "esc"
      Then the command bar is shut
      And the search reads "ship"
      And "BACKLOG" carries "Ship it"

    Scenario: ⌘K gives commands and leaves the search alone
      Given I added a task titled "Write the spec"
      And I added a task titled "Ship it"
      When I open the window
      And I press "cmd+k"
      And I type "spec"
      Then the command bar is open
      And the search reads ""
      And "BACKLOG" carries "Ship it"

  Rule: A card is dragged out of a column longer than the window

    Scenario: a card dragged out of a long column lands where it is dropped, and the column does not scroll
      Given a window of 1000 by 600
      And I added 30 tasks to "todo"
      When I open the window
      And I drag the card "todo 2" onto "DONE"
      Then "DONE" carries "todo 2"
      And "TODO" does not carry "todo 2"

  Rule: A series says what it did, what is on the board, and what can be done to it

    @window-series-the-detail-reads-its-figures-and-occurrences
    Scenario: the series shown says what it did so far, what is on the board now, every occurrence, and its actions
      Given recurrence is on in the window
      And I added a task titled "Stand-up" coming back "every day"
      And task 1 was skipped
      When I open the window
      And I click the tab "SERIES"
      Then the series shown says "So far", "2 made · 0 done · 1 skipped · 0 missed"
      And the series shown says "On the board now", "#2 Stand-up — todo"
      And the occurrences read "#2 todo", "#1 skipped"
      And the series shown offers "Edit the series", "Skip the next", "Stop", "Delete…"

  Rule: Objectives gathered go in one act

    @window-objectives-gathered-go-in-one-act
    Scenario: objectives gathered with ⌘-click are deleted in one act, the fate of their tasks asked once
      Given I added an objective titled "Ship cairn"
      And I added an objective titled "Keep it honest"
      And I added a task titled "Write the spec" serving objective 1
      And I added a task titled "Check the facts" serving objective 2
      When I open the window
      And I click the tab "OBJECTIVES"
      And I click the objective "Ship cairn"
      And I ⌘-click the objective "Keep it honest"
      And I press "cmd+backspace"
      Then the deletion asks about the tasks "#1, #2"
      When I choose "Detach" for the tasks
      Then the deletion is confirmed by "Delete #1 and #2"
      When I confirm the deletion
      Then objective 1 is gone
      And objective 2 is gone
      And task 1 serves nothing
      And task 2 serves nothing

  Rule: An objective's work is walked with the keyboard

    @window-an-objectives-work-is-walked-with-the-keyboard
    Scenario: tab from the tree reaches the work, the arrows walk it, enter opens a task
      Given I added an objective titled "Ship the board"
      And I added a task titled "Write the spec" with the state "current" serving objective 1
      And I added a task titled "Ship it" with the state "todo" serving objective 1
      When I open the window
      And I click the tab "OBJECTIVES"
      And I click the objective "Ship the board"
      And I press "tab"
      Then the keyboard is on the work "Write the spec"
      When I press "down"
      Then the keyboard is on the work "Ship it"
      When I press "down"
      Then the keyboard is on the work "+ New task serving it"
      When I press "up"
      And I press "enter"
      Then the form is open on task 2

  Rule: The switcher says what choosing does, and opens a folder

    @window-the-switcher-says-what-choosing-does
    Scenario: the switcher says what choosing each workspace does, then lists the recent folders
      Given the workspace "work", the default
      And the workspace "home" is kept
      And the recent folder "scratch", opened yesterday
      And the recent folder "trip", which is gone
      When I open the window on the workspace "work"
      And I click the pill of the workspace "work"
      Then the switcher says "work", "this window"
      And the switcher says "home", "opens a new window"
      And the switcher says "scratch", "opened yesterday"
      And the switcher says "trip", "not found now"
      And the switcher ends on "Open a folder…", "New workspace…", "Settings of work…"
      When I click "home"
      And I click the pill of the workspace "work"
      Then the switcher says "home", "open · brings it forward"

    @window-a-folder-typed-opens
    Scenario: a folder typed opens in a window of its own; a folder that is not there is refused
      Given the workspace "work", the default
      And the folder "scratch"
      When I open the window on the workspace "work"
      And I click the pill of the workspace "work"
      And I click "Open a folder…"
      And I type the folder "elsewhere"
      And I press "enter"
      Then the window says "is not there"
      When I press "cmd+a"
      And I type the folder "scratch"
      And I press "enter"
      And I click the pill of the workspace "work"
      Then the switcher says "scratch", "open · brings it forward"

    @window-the-switcher-opens-the-settings
    Scenario: the switcher's last line opens the settings of this workspace
      Given the workspace "work", the default
      When I open the window on the workspace "work"
      And I click the pill of the workspace "work"
      And I click "Settings of work…"
      Then the panel is headed "Settings"

    @window-a-v1-board-is-offered-when-the-window-opens
    Scenario: a v1 board is offered when the window opens, and comes in on Import
      Given a v1 board in my home holds a task titled "Old work"
      When I open the window
      Then the window says "A v1 board holds 1 task"
      When I click "Import"
      Then the card "Old work" is drawn whole

    @window-a-v1-board-waits-on-not-now
    Scenario: Not now leaves the v1 board where it is
      Given a v1 board in my home holds a task titled "Old work"
      When I open the window
      And I click "Not now"
      Then there are no tasks

    @window-a-label-filter-says-or-and-not
    Scenario: a label filter keeps one label or another and leaves one out
      Given I added a task titled "A"
      And I added a task titled "B"
      And I added a task titled "C"
      And I edited task 1 with the labels "ui"
      And I edited task 2 with the labels "sync", "wip"
      And I edited task 3 with the labels "docs"
      When I open the window
      And I set the filter "label" to "ui"
      And I click the filter "label"
      And I press "down"
      And I press "space"
      Then the board says it is filtered by "label ui or sync"
      When I press "down" 2 times
      And I press "n"
      Then the board says it is filtered by "label ui or sync, label not wip"
      And the board says nothing of "B"
      And the card "A" is drawn whole

  Rule: ⌘Z undoes what was done in the window

    @window-cmd-z-undoes-and-redoes
    Scenario: ⌘Z undoes the last act done in the window, ⇧⌘Z redoes it, and an act from before the window opened stays
      Given I added a task titled "Write the spec"
      When I open the window
      And I click the card "Write the spec"
      And I press "m"
      And I press "down"
      And I press "enter"
      Then task 1 is in the column "current"
      When I press "cmd+z"
      Then task 1 is in the column "backlog"
      When I press "cmd+shift+z"
      Then task 1 is in the column "current"
      When I press "cmd+z"
      And I press "cmd+z"
      Then the window refuses with "nothing-to-undo"
      And task 1 is in the column "backlog"

  Rule: A task given up is dropped, and can come back

    @window-a-dropped-task-says-why-and-comes-back
    Scenario: a card dropped from its menu goes to done marked with why, and Bring back puts it where it was
      Given I added a task titled "Write the spec" with the state "todo"
      When I open the window
      And I right-click the card "Write the spec"
      And I click "Drop…" in the menu
      And I type "not needed"
      And I press "enter"
      Then task 1 is in the column "done"
      And the card "Write the spec" says "⊘ not needed"
      When I right-click the card "Write the spec"
      And I click "Bring back" in the menu
      Then task 1 is in the column "todo"

  Rule: The devices sheet adds a device on one tab and joins one on the other

    @gui-the-devices-sheet-has-two-tabs
    Scenario: the devices sheet opens on Add a device, and Join a device takes a link
      When I open the window
      And I press "cmd+shift+d"
      Then the window offers the tab "Add a device"
      When I click the tab "Join a device"
      Then the window says "Paste the link that another device of yours made"
      And the field "Join with a link" reads ""

  Rule: A device with no board yet opens on a welcome

    @gui-welcome-a-new-device
    Scenario: a new device opens on a welcome, and a new board starts there
      When I open the window on the own board of this device
      Then the window says "This device has no board yet."
      When I click "Start a new board on this device"
      Then the window is on the board

  Rule: A sheet scrolls when the window is too small for it

    @window-the-help-scrolls-in-a-small-window
    Scenario: the help in a small window fits it, and scrolls to its last key
      Given a window of 960 by 620
      When I open the window
      And I press "?"
      Then the sheet "this help" stands inside the window
      When I scroll down over the sheet "this help"
      Then "quit cairn" shows inside the sheet "this help"

    @window-a-long-sheet-scrolls-in-a-small-window
    Scenario: a long sheet in a small window fits it, and scrolls to its end
      Given a window of 960 by 620
      And I added 20 tasks to "todo"
      And I deleted the tasks 1 to 20
      When I open the window
      And I press "shift+t"
      Then the sheet "Trash" stands inside the window
      When I scroll down over the sheet "Trash"
      Then "todo 1" shows inside the sheet "Trash"

    @window-the-command-bar-scrolls-in-a-small-window
    Scenario: the command bar in a small window fits it, and the line the arrows choose stays in sight
      Given a window of 960 by 620
      And I added a task titled "Write the spec"
      When I open the window
      And I click the card "Write the spec"
      And I press "cmd+k"
      And I press "down" 40 times
      Then the chosen line of the command bar is in sight
