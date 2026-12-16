import 'package:flutter_test/flutter_test.dart';
import 'package:legacy_notes_flutter/utils.dart';

void main() {
  test('formats a date', () {
    expect(formatDate(DateTime(2020, 1, 2)), '2020-01-02');
  });
}
