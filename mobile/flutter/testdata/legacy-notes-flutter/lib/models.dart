class Note {
  String id;
  String title;
  String? body;
  String updatedAt;
  bool dirty = false;

  Note(this.id, this.title, this.body, this.updatedAt);

  Note.fromJson(dynamic j)
      : id = j['id'] as String,
        title = j['title'] as String,
        body = j['body'],
        updatedAt = j['updated_at'] as String;

  Map<String, dynamic> toJson() =>
      {'id': id, 'title': title, 'body': body, 'updated_at': updatedAt};
}
