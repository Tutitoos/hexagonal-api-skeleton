import Foundation

class Note: NSObject, NSCoding {
    var id: String
    var title: String
    var body: String
    var updatedAt: Date
    var dirty = false

    init(id: String, title: String, body: String, updatedAt: Date) {
        self.id = id
        self.title = title
        self.body = body
        self.updatedAt = updatedAt
    }

    required init?(coder aDecoder: NSCoder) {
        id = aDecoder.decodeObject(forKey: "id") as! String
        title = aDecoder.decodeObject(forKey: "title") as! String
        body = aDecoder.decodeObject(forKey: "body") as! String
        updatedAt = aDecoder.decodeObject(forKey: "updatedAt") as! Date
    }

    func encode(with aCoder: NSCoder) {
        aCoder.encode(id, forKey: "id")
        aCoder.encode(title, forKey: "title")
        aCoder.encode(body, forKey: "body")
        aCoder.encode(updatedAt, forKey: "updatedAt")
    }
}

class User {
    var name = ""
    var token = ""
    var isPro = false
}
