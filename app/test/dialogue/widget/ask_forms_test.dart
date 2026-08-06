// The forms, driven the way a finger would.
//
// Each test pumps one form, interacts, and asserts the *typed* answers that
// come out: the widgets construct `TripAnswers`/`PartyAnswers`/
// `ConfirmAnswers`, and `.toContent()` is the only JSON step. The headers are
// asserted against the generated `AskForm.message`, so a reworded contract
// shows up here, not in a screenshot diff.

import 'package:booking_app/_core/generated/booking_dialogue.dart';
import 'package:booking_app/_core/theme/model/app_theme.dart';
import 'package:booking_app/autopilot/controls.dart';
import 'package:booking_app/dialogue/widget/confirm_form.dart';
import 'package:booking_app/dialogue/widget/party_form.dart';
import 'package:booking_app/dialogue/widget/trip_form.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

// A pump host is what a widget test needs, not a widget class.
// ignore: avoid-returning-widgets
Widget _host(Widget child) => MaterialApp(
  theme: AppTheme().lightTheme,
  home: Scaffold(body: child),
);

void main() {
  testWidgets('the trip form submits typed answers', (tester) async {
    TripAnswers? submitted;
    await tester.pumpWidget(
      _host(
        TripForm(
          onSubmit: (answers) => submitted = answers,
          onDecline: () {},
        ),
      ),
    );

    expect(find.text(trip.message), findsOneWidget);

    await tester.enterText(find.byKey(const ValueKey('destination')), 'OSL');
    await tester.enterText(find.byKey(const ValueKey('dates')), '2026-10-01/2026-10-05');
    await tester.tap(find.byKey(DemoControls.tripSubmit));

    expect(submitted, isNotNull);
    expect(submitted!.destination, equals('OSL'));
    expect(submitted!.toContent(), equals({'destination': 'OSL', 'dates': '2026-10-01/2026-10-05'}));
  });

  testWidgets('the party form cannot express a party of four billion', (tester) async {
    PartyAnswers? submitted;
    await tester.pumpWidget(
      _host(
        PartyForm(
          onSubmit: (answers) => submitted = answers,
          onDecline: () {},
        ),
      ),
    );

    expect(find.text(party.message), findsOneWidget);

    // The slider is bounded 1..9 by the same contract line the schema and the
    // server-side parser carry; the widget has no way past it.
    await tester.tap(find.byKey(DemoControls.partySubmit));
    expect(submitted, isNotNull);
    expect(submitted!.travellers, inInclusiveRange(1, 9));
    expect(submitted!.toContent()['cabin'], equals(submitted!.cabin.wire));
  });

  testWidgets('the confirmation form offers booked, amend, and decline', (tester) async {
    final confirmations = <ConfirmAnswers>[];
    var declined = false;
    await tester.pumpWidget(
      _host(
        ConfirmForm(
          onSubmit: confirmations.add,
          onDecline: () => declined = true,
        ),
      ),
    );

    expect(find.text(confirm.message), findsOneWidget);

    await tester.tap(find.byKey(DemoControls.confirmSubmit));
    // confirm=false is the contract's back edge, not a decline.
    await tester.tap(find.byKey(const ValueKey('amend')));
    await tester.tap(find.byKey(const ValueKey('decline')));

    expect(confirmations.map((answers) => answers.confirm), equals([true, false]));
    expect(declined, isTrue);
  });
}
